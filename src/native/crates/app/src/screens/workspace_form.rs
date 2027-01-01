// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V033 · Workspace creation and shared mission picker.
use super::*;
use crate::screens::missions::{GROUPS, NOTE};
use ui::forms::Action;

pub(super) fn live_name(s: &str) -> String {
    s.chars()
        .map(|c| c.to_ascii_lowercase())
        .filter_map(|c| match c {
            'a'..='z' | '0'..='9' | '-' => Some(c),
            '_' | ' ' | '\t' => Some('-'),
            _ => None,
        })
        .collect()
}
pub(super) fn slug(s: &str) -> String {
    live_name(s)
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
fn default_mission() -> &'static str {
    GROUPS
        .iter()
        .flat_map(|(_, items)| items.iter())
        .find(|(name, _)| *name == "Full Stack")
        .expect("the bundled templates include Full Stack")
        .1
}
fn submit(t: &mut Desktop, cx: &mut Cx) {
    let name = slug(&t.work.value("Name", cx));
    if name.is_empty() {
        t.work.error = "Enter a workspace name.".into();
        return;
    }
    let body = json!({"workspace":{"name":name,"icon":"","description":t.work.value("Mission",cx),
        "workingDirectory":t.work.value("Working directory",cx),"selfLearningLoopNote":t.work.value("Self-learning loop",cx)}});
    t.save(
        call!(r::post_workspaces(&Default::default()).json(&body)),
        move |t, v, _| {
            let id = if t.demo {
                format!("demo-{}", t.board.spaces.len())
            } else {
                string(&v["workspace"], "id").into()
            };
            if !id.is_empty() && t.board.space(&id).is_none() {
                t.board.spaces.push(Space {
                    id: id.clone(),
                    name,
                    ..Default::default()
                })
            }
            t.work.clear();
            t.visit(if id.is_empty() {
                "/".into()
            } else {
                format!("/workspaces/{id}")
            })
        },
        cx,
    )
}
fn choose(t: &mut Desktop, _: &mut Window, cx: &mut Cx) {
    if t.work.choosing_directory {
        return;
    }
    let Some(field) = t.work.fields.get(&t.work.key("Working directory")).cloned() else {
        return;
    };
    t.work.choosing_directory = true;
    let select = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |view, cx| {
        let paths = select.await;
        let _ = view.update(cx, |t, cx| {
            t.work.choosing_directory = false;
            if let Ok(Ok(Some(paths))) = paths
                && let Some(path) = paths.first()
                && t.work.fields.get(&t.work.key("Working directory")) == Some(&field)
            {
                field.update(cx, |e, cx| e.set_value(&path.to_string_lossy(), cx));
            }
            cx.notify();
        });
    })
    .detach();
}
pub(super) fn directory(t: &mut Desktop, initial: &str, p: Palette, cx: &mut Cx) -> Div {
    let settings = base(&t.path).ends_with("/settings");
    let input = t.field("Working directory", initial, 1, p, cx);
    let choosing = t.work.choosing_directory;
    let browse = Action::Secondary
        .render(
            "browse-directory",
            if choosing {
                if settings { "Choosing" } else { "Choosing…" }
            } else {
                "Browse"
            },
            p,
            choosing,
            cx.listener(|t, _, w, cx| {
                choose(t, w, cx);
                cx.notify();
            }),
        )
        .h(px(42.))
        .when(!settings, |d| {
            d.px(px(16.)).rounded(px(8.)).border_color(rgb(p.rail))
        });
    let hint_path = if cfg!(windows) {
        r"C:\Users\you\Code\project"
    } else if cfg!(target_os = "linux") {
        "/home/you/code/project"
    } else {
        "/Users/you/Code/project"
    };
    column()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .child(
            row()
                .justify_between()
                .child(caption(
                    if settings {
                        "Working Directory"
                    } else {
                        "Working directory"
                    },
                    p,
                ))
                .when(!settings, |d| {
                    d.child(hint("Optional", p).text_color(rgb(p.muted)))
                }),
        )
        .child(
            row()
                .gap(px(8.))
                .child(placeholder(input, hint_path, p, cx))
                .child(browse),
        )
        .child(hint(
            if settings {
                "Optional. Absolute path the agent should work in."
            } else {
                "The absolute path the agent starts in on its machine."
            },
            p,
        ))
}
pub(super) fn placeholder(input: Entity<Editor>, label: &'static str, p: Palette, cx: &Cx) -> Div {
    let empty = input.read(cx).value().is_empty();
    let is_name = label == "my-saas-backend";
    let is_path = label.starts_with('/') || label.starts_with("C:");
    let inset = input.read(cx).leading_icon;
    let focus = input.focus_handle(cx);
    fill().relative().when(inset, |d| d.on_mouse_down(gpui::MouseButton::Left,move |_,w,cx| w.focus(&focus,cx)))
        .child(input).when(empty || inset, |d| {
        let mut prompt = row().absolute().top(px(11.)).left(px(13.)).right(px(10.)).gap(px(12.));
        if inset {
            let shape = if is_name {
                r#"<path stroke-width="2" d="M5 8h14a1 1 0 011 1v10a1 1 0 01-1 1H5a1 1 0 01-1-1V9a1 1 0 011-1ZM9 13v2m6-2v2M4 14H1m19 0h3M12 8V4H8"/>"#
            } else {
                r#"<path stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z"/>"#
            };
            prompt=prompt.child(icon(shape,16.,p.muted));
        }
        d.child(prompt.when(empty,|d|d.child(text(label,14.,20.,if p.stage == ui::theme::DARK.stage || p.stage == 0x09090b {0x52525c} else {p.muted}).min_w_0().truncate()
            .when(is_name, |d| d.font_weight(FontWeight::BOLD))
            .when(is_path && inset, |d| d.font_family(ui::fonts::system_mono())))))
    })
}
fn pick(t: &mut Desktop, mission: &str, cx: &mut Cx) {
    let old = t.work.value("Mission", cx);
    if old == mission {
        return;
    }
    let custom = !old.trim().is_empty()
        && !GROUPS
            .iter()
            .any(|(_, items)| items.iter().any(|(_, m)| *m == old.trim()));
    t.work.set("undo", if custom { old } else { String::new() });
    t.work.set("applied", mission);
    t.work.replace("Mission", mission, cx)
}
pub(super) fn templates(t: &mut Desktop, initial: &str, p: Palette, cx: &mut Cx) -> Div {
    let current = t.work.value("Mission", cx);
    let applied = if current.is_empty() {
        initial
    } else {
        &current
    };
    let mut chips = actions();
    let dark = p.stage == ui::theme::DARK.stage;
    let chip_palette = Palette {
        rail: if dark { p.rail } else { p.line },
        button: if dark { 0xd4d4d8 } else { 0x364153 },
        ..p
    };
    let mut title = row()
        .min_h(px(17.5))
        .gap(px(8.))
        .child(caption("Start from a template", p))
        .child(hint("Optional", p).text_color(rgb(p.muted)));
    if !t.work.get("undo").is_empty() && t.work.get("applied") == current {
        title = title
            .child(fill())
            .child(chip("Undo", false, p, cx, |t, _, cx| {
                t.work
                    .replace("Mission", &t.work.get("undo").to_owned(), cx);
                t.work.set("undo", "")
            }))
    }
    let group = t.work.get("category");
    if let Some(&(label, items)) = GROUPS.iter().find(|(g, items)| {
        *g == group
            || group.is_empty()
                && items.len() > 1
                && items.iter().any(|(_, m)| *m == applied.trim())
    }) {
        chips = chips.child(
            button(
                "template-back",
                "Back to all categories",
                p,
                cx,
                |t, _, _| t.work.set("category", "all"),
            )
            .tooltip(ui::tooltip::title("Back to all categories"))
            .h(px(26.5))
            .gap(px(4.))
            .px(px(8.))
            .child(icon(
                r#"<path stroke-width="2.5" d="M15 19l-7-7 7-7"/>"#,
                12.,
                p.quiet,
            ))
            .child(hint(label, p).font_weight(FontWeight::BOLD)),
        );
        for &(name, mission) in items {
            chips = chips.child(
                chip(
                    name,
                    current.trim() == mission,
                    chip_palette,
                    cx,
                    move |t, _, cx| pick(t, mission, cx),
                )
                .h(px(26.5))
                .rounded(px(6.)),
            )
        }
    } else {
        for &(label, items) in GROUPS {
            chips = chips.child(
                chip(
                    label,
                    items.iter().any(|(_, m)| *m == current.trim()),
                    chip_palette,
                    cx,
                    move |t, _, cx| {
                        if items.len() == 1 {
                            pick(t, items[0].1, cx)
                        } else {
                            t.work.set("category", label)
                        }
                    },
                )
                .h(px(26.5))
                .rounded(px(6.)),
            )
        }
    }
    column().gap(px(8.)).child(title).child(chips)
}
pub(super) fn texts(
    t: &mut Desktop,
    mission: &str,
    note: &str,
    stack: bool,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let mut fields = div().flex().gap(px(24.)).when(stack, |d| d.flex_col());
    for (label, initial, default, help) in [
        (
            "Mission",
            mission,
            default_mission(),
            "Every agent working here reads this first. Markdown is supported.",
        ),
        (
            "Self-learning loop",
            note,
            NOTE,
            "Appended to every task an agent is given here.",
        ),
    ] {
        let field = t.field(label, initial, 12, p, cx);
        let title = row().justify_between().child(caption(label, p)).when(
            field.read(cx).value() != default,
            |d| {
                d.child(
                    button(
                        format!("reset-{label}"),
                        "Restore default",
                        p,
                        cx,
                        move |t, _, cx| t.work.replace(label, default, cx),
                    )
                    .child(hint("Restore default", p)),
                )
            },
        );
        fields = fields.child(
            column()
                .min_w_0()
                .when(!stack, |d| d.flex_1())
                .gap(px(6.))
                .child(title)
                .child(
                    placeholder(
                        field,
                        if label == "Mission" {
                            "What are we building? Describe the mission of this workspace..."
                        } else {
                            "Upon completing the task, evaluate your execution path..."
                        },
                        p,
                        cx,
                    )
                    .flex_none(),
                )
                .child(hint(help, p)),
        )
    }
    column()
        .gap(px(24.))
        .child(templates(t, mission, p, cx))
        .child(fields)
}
pub(super) fn header(parent: &str, title: &str, back: String, p: Palette, cx: &Cx) -> Div {
    let cancel = back.clone();
    row()
        .h(px(49.))
        .flex_shrink_0()
        .gap(px(8.))
        .px(px(16.))
        .border_b_1()
        .border_color(rgb(p.line))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            button("back", parent.to_owned(), p, cx, move |t, _, _| {
                t.visit(back.clone())
            })
            .child(text(parent.to_owned(), 12., 16., p.quiet).truncate()),
        )
        .child(icon(r#"<path d="M9 5l7 7-7 7"/>"#, 12., p.rail))
        .child(
            text(title.to_owned(), 14., 20., p.ink)
                .debug_selector(|| "page-heading".into())
                .truncate()
                .flex_1(),
        )
        .child(
            button("close", "Cancel", p, cx, move |t, _, _| {
                t.visit(cancel.clone())
            })
            .debug_selector(|| "form-close".into())
            .p(px(6.))
            .child(icon(
                r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#,
                20.,
                p.quiet,
            )),
        )
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let stack = t.work.stack;
    let name = t.field("Name", "", 1, p, cx);
    let enabled = !slug(name.read(cx).value()).is_empty() && !t.work.saving;
    let top = div()
        .flex()
        .gap(px(24.))
        .when(stack, |d| d.flex_col())
        .child(
            column()
                .min_w_0()
                .when(!stack, |d| d.flex_1())
                .gap(px(6.))
                .child(
                    row()
                        .child(caption("Name ", p))
                        .child(text("*", 12., 16., 0xef4444)),
                )
                .child(row().child(placeholder(name, "my-saas-backend", p, cx)))
                .child(hint(
                    "Lowercase letters, numbers and dashes. Spaces turn into dashes as you type.",
                    p,
                )),
        )
        .child(directory(t, "", p, cx).when(stack, |d| d.flex_none()));
    let footer = div()
        .flex()
        .border_t_1()
        .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
        .bg(gpui::rgba(if t.dark { 0x09090b66 } else { 0xf9fafb99 }))
        .rounded_b(px(12.))
        .gap(px(if small { 8. } else { 12. }))
        .px(px(if small { 16. } else { 24. }))
        .py(px(if small { 16. } else { 12. }))
        .when(small, |d| d.flex_col_reverse())
        .when(!small, |d| {
            d.items_center().child(
                text(
                    if cfg!(target_os = "macos") {
                        "Cmd ⌘ + Enter to create"
                    } else {
                        "Ctrl + Enter to create"
                    },
                    10.,
                    15.,
                    p.muted,
                )
                .font_weight(FontWeight::MEDIUM)
                .flex_1(),
            )
        })
        .child(Action::Cancel.render(
            "cancel-workspace",
            "Cancel",
            p,
            false,
            cx.listener(|t, _, _, cx| {
                t.visit("/".into());
                cx.notify()
            }),
        ))
        .child(Action::Primary.render(
            "create-workspace",
            if t.work.saving {
                "Creating…"
            } else {
                "Create Workspace"
            },
            p,
            !enabled,
            cx.listener(|t, _, _, cx| {
                submit(t, cx);
                cx.notify()
            }),
        ));
    let form = card(p)
        .child(
            column()
                .p(px(if small { 16. } else { 24. }))
                .gap(px(24.))
                .child(top)
                .child(texts(t, default_mission(), NOTE, stack, p, cx)),
        )
        .child(footer);
    column().flex_1().min_h_0().pt(crate::screens::page_top(48.)).pb(px(if small{24.}else{16.})).px(px(if small{8.}else{0.})).pr(px(if small{8.}else{6.})).on_key_down(cx.listener(|t,e:&KeyDownEvent,_,cx|{
        let k=&e.keystroke;
        if k.key=="enter"&&(k.modifiers.control||k.modifiers.platform){submit(t,cx);cx.stop_propagation();cx.notify()}
    })).child(header("Workspaces","New Workspace","/".into(),p,cx))
    .child(scroll("create-workspace").items_center().px(px(if small{12.}else{16.})).pr(px(if small{18.}else{16.})).pt(px(if small{24.}else{56.}))
        .child(column().w_full().max_w(px(if stack{768.}else{1024.})).flex_shrink_0()
        .child(column().text_center().px(px(8.)).gap(px(8.)).mb(px(if small{24.}else{32.}))
            .child(ui::rows::tracked("What are you building?",if small{20.}else{30.},if small{-0.5}else{-0.75},if t.dark{0xe4e4e7}else{p.button},FontWeight::BLACK).line_height(px(if small{28.}else{36.})).justify_center())
            .child(text("A workspace is where you and an agent share tasks, memory and skills for one project.",if small{12.}else{14.},if small{16.}else{20.},p.quiet).font_weight(FontWeight::MEDIUM)))
        .child(form)))
}
#[test]
fn workspace_defaults() {
    assert_eq!(slug("  A_B---9  !"), "a-b-9");
    assert_eq!(slug("! --"), "");
    assert!(default_mission().contains("full-stack"));
    assert!(NOTE.contains("Self-learning loop"));
}
