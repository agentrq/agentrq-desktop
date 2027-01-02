// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Inline project property menus and versioned edits.

use super::*;
use ui::popover::Opener;

use gpui::{Focusable, KeyDownEvent, Window};
use ui::{
    editor::{Editor, EditorEvent, Inline, Mode},
    picker::Picker,
};

pub(in crate::screens) struct ProjectMenu {
    key: &'static str,
    search: gpui::Entity<Editor>,
    picker: Picker,
    values: Vec<String>,
    scroll: gpui::ScrollHandle,
    trigger: gpui::FocusHandle,
    version: i64,
}

fn member_name(member: &Value) -> &str {
    match s(&member["name"]) {
        "" => s(&member["email"]),
        name => name,
    }
}
fn property_options(key: &str, members: &[Value]) -> Vec<(String, String)> {
    if key == "lead" {
        return std::iter::once((String::new(), "No lead".into()))
            .chain(
                members
                    .iter()
                    .map(|m| (s(&m["userId"]).into(), member_name(m).into())),
            )
            .collect();
    }
    label_options(if key == "status" { STATUS } else { PRIORITY })
}
fn project_value<'a>(project: &'a Value, key: &str) -> &'a str {
    if key == "lead" {
        s(&project[key]["userId"])
    } else {
        s(&project[key])
    }
}
fn open_property(p: &mut Page, key: &'static str, w: &mut Window, cx: &mut Ctx<Page>) {
    if p.busy {
        return;
    }
    p.choices.remove("calendar");
    let project = &p.data["detail"]["project"];
    let current = project_value(project, key);
    let (values, items): (Vec<_>, Vec<_>) =
        property_options(key, list(&p.data["roster"]["members"]))
            .into_iter()
            .unzip();
    let mut picker = Picker::default();
    picker.items = items;
    picker.selected = values
        .iter()
        .position(|id| id == current)
        .unwrap_or(usize::MAX);
    picker.show();
    let search = cx.new(|cx| {
        let placeholder = match key {
            "status" => "Search statuses",
            "priority" => "Search priorities",
            _ => "Search members",
        };
        let mut e = Editor::new(Mode::Field, placeholder, p.p, cx);
        e.placeholder = Some(placeholder);
        e.unframed();
        e.inline = Some(Inline {
            size: 12.,
            weight: FontWeight::NORMAL,
            line: 16.,
            height: 16.,
        });
        e
    });
    cx.subscribe(&search, |p, field, event, cx| {
        if matches!(event, EditorEvent::Changed)
            && let Some(m) = p.project_menu.as_mut()
            && m.search == field
        {
            m.picker.query = field.read(cx).value().into();
            m.picker.active = (!m.picker.rows().is_empty()).then_some(0);
            m.scroll.scroll_to_item(0);
            cx.notify();
        }
    })
    .detach();
    w.focus(&search.focus_handle(cx), cx);
    let scroll = gpui::ScrollHandle::new();
    if let Some(pos) = picker.active {
        scroll.scroll_to_item(pos)
    }
    p.project_menu = Some(ProjectMenu {
        key,
        search,
        picker,
        values,
        scroll,
        trigger: p.issue_handles[key].clone(),
        version: project["version"].as_i64().unwrap_or_default(),
    });
    cx.notify();
}

fn property_patch(key: &str, value: &str, version: i64) -> Value {
    let field = if key == "lead" { "leadUserId" } else { key };
    json!({(field):value,"version":version})
}
pub(in crate::screens) fn save_property(
    p: &mut Page,
    key: &str,
    value: &str,
    version: i64,
    cx: &mut Ctx<Page>,
) {
    if project_value(&p.data["detail"]["project"], key) == value {
        return;
    }
    let fields = property_patch(key, value, version);
    p.run(
        request!(
            r::patch_teams_team_projects_id(&p.segment(2), &p.segment(4), &Default::default())
                .json(&fields)
        ),
        |p, _, _| p.reload_team(),
        cx,
    );
}
fn close_property(p: &mut Page, pick: Option<usize>, w: &mut Window, cx: &mut Ctx<Page>) {
    if let Some(m) = p.project_menu.take() {
        w.focus(&m.trigger, cx);
        if let Some(i) = pick
            && let Some(id) = m.values.get(i)
        {
            save_property(p, m.key, id, m.version, cx)
        }
        cx.notify()
    }
}

pub(in crate::screens) fn property_mark(p: &Page, key: &str, value: &str, cx: &Ctx<Page>) -> View {
    match key {
        "status" => div().child(status_mark(p, value)),
        "priority" => priority_mark(p, value),
        _ => div().when_some(
            list(&p.data["roster"]["members"])
                .iter()
                .find(|m| m["userId"] == value),
            |d, m| d.child(p.avatar(m, 16., cx)),
        ),
    }
}

pub(super) fn property_menu(
    p: &mut Page,
    project: &Value,
    key: &'static str,
    cx: &mut Ctx<Page>,
) -> View {
    let focus = p
        .issue_handles
        .entry(key.into())
        .or_insert_with(|| cx.focus_handle().tab_stop(true))
        .clone();
    let value = project_value(project, key);
    let name = match key {
        "lead" if value.is_empty() => "No lead".into(),
        "lead" => member_name(&project["lead"]).to_owned(),
        _ => label(value),
    };
    let open = p.project_menu.as_ref().is_some_and(|m| m.key == key);
    let hover = if p.dark { 0x27272a } else { 0xf3f4f6 };
    let ring = p.p.ring;
    let trigger = row().id(key);
    #[cfg(test)]
    let trigger = ui::rows::watch_target(trigger, format!("Project {key}"));
    let trigger = trigger
        .track_focus(&focus)
        .role(Role::ComboBox)
        .aria_label(format!("Project {key}"))
        .aria_value(name.clone())
        .debug_selector(|| format!("Project {key}"))
        .opener(
            open,
            cx.listener(|p, _, w, cx| close_property(p, None, w, cx)),
        )
        .flex_nowrap()
        .when(key == "lead", |d| {
            d.max_w(px(if p.small { 232. } else { 320. }))
        })
        .h(px(28.))
        .px(px(6.))
        .mx(px(-6.))
        .rounded(px(6.))
        .cursor_pointer()
        .focus_visible(move |d| d.shadow(ui::theme::ring(ring, 2.)))
        .hover(move |d| d.bg(rgb(hover)))
        .when(!value.is_empty(), |d| {
            d.child(property_mark(p, key, value, cx))
        })
        .child(line(name, 12., 16., p.p.button).min_w_0().truncate())
        .on_click(cx.listener(move |p, _, w, cx| {
            if open {
                close_property(p, None, w, cx)
            } else {
                open_property(p, key, w, cx)
            }
        }))
        .on_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
            if !open && matches!(e.keystroke.key.as_str(), "up" | "down" | "space" | "enter") {
                open_property(p, key, w, cx);
                cx.stop_propagation()
            }
        }));
    let root = col().flex_none().items_start().child(trigger);
    let Some(m) = p.project_menu.as_ref().filter(|m| m.key == key) else {
        return root;
    };
    let mut options = div()
        .id("options")
        .role(Role::ListBox)
        .aria_label(label(key))
        .max_h(px(256.))
        .overflow_y_scroll()
        .track_scroll(&m.scroll);
    let rows = m.picker.rows();
    if rows.is_empty() {
        options = options.child(p.help("No match").px(px(8.)).py(px(6.)))
    }
    for (pos, (i, name)) in rows.into_iter().enumerate() {
        let selected = i == m.picker.selected;
        let active = m.picker.active == Some(pos);
        let option = row().id(("option", i));
        #[cfg(test)]
        let option = ui::rows::watch_target(option, name.to_owned());
        options = options.child(
            option
                .role(Role::ListBoxOption)
                .aria_label(name.to_owned())
                .aria_selected(selected)
                .cursor_pointer()
                .flex_nowrap()
                .px(px(8.))
                .h(px(32.))
                .rounded(px(6.))
                .when(active, |d| d.bg(rgb(hover)))
                .on_mouse_move(cx.listener(move |p, _, _, cx| {
                    if let Some(m) = p.project_menu.as_mut()
                        && m.picker.active != Some(pos)
                    {
                        m.picker.active = Some(pos);
                        cx.notify()
                    }
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |p, _, w, cx| {
                        close_property(p, Some(i), w, cx);
                        cx.stop_propagation()
                    }),
                )
                .child(
                    div()
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(property_mark(p, key, &m.values[i], cx)),
                )
                .child(
                    line(name.to_owned(), 12., 16., p.p.button)
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .flex_1()
                        .truncate(),
                )
                .when(selected, |d| {
                    d.child(ui::icons::icon(
                        r#"<path stroke-width="2.5" d="m5 13 4 4L19 7"/>"#,
                        14.,
                        p.p.ink,
                    ))
                }),
        );
    }
    let popup = col()
        .id("project-options")
        .occlude()
        .w(px(288.))
        .gap(px(4.))
        .p(px(4.))
        .mt(px(36.))
        .ml(px(-6.))
        .bg(rgb(p.p.stage))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(12.))
        .shadow(ui::theme::shadow_lg())
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.project_menu = None;
            cx.notify()
        }))
        .child(
            div()
                .h(px(32.))
                .border_1()
                .border_color(rgb(if p.dark { p.p.rail } else { p.p.line }))
                .bg(rgb(p.p.hover))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(7.))
                .child(m.search.clone())
                .map(|d| {
                    ui::editor::Frame(d, m.search.clone(), ui::editor::Feedback::Border(p.p.muted))
                }),
        )
        .child(options)
        .capture_key_down(cx.listener(|p, e: &KeyDownEvent, w, cx| {
            let Some(m) = p.project_menu.as_mut() else {
                return;
            };
            let key = e.keystroke.key.as_str();
            match key {
                "escape" | "tab" => close_property(p, None, w, cx),
                "up" | "down" => {
                    m.picker.key(key, std::time::Instant::now());
                    if let Some(pos) = m.picker.active {
                        m.scroll.scroll_to_item(pos)
                    }
                    cx.notify()
                }
                "enter" => {
                    if let Some((i, _)) = m
                        .picker
                        .active
                        .and_then(|pos| m.picker.rows().get(pos).copied())
                    {
                        close_property(p, Some(i), w, cx)
                    }
                }
                _ => return,
            }
            if key != "tab" {
                cx.stop_propagation()
            }
        }));
    root.child(ui::Layer::popup(popup))
}

#[test]
fn inline_project_edits_only_patch_the_displayed_version_and_one_property() {
    let members = json!([{"userId":"x","name":"","email":"x@example.org"}]);
    assert_eq!(
        property_options("lead", list(&members)),
        vec![
            ("".into(), "No lead".into()),
            ("x".into(), "x@example.org".into())
        ]
    );
    assert_eq!(
        property_options("status", &[]).last().unwrap().0,
        "archived"
    );
    assert_eq!(
        property_options("priority", &[]).last().unwrap().1,
        "No priority"
    );
    assert_eq!(project_value(&example(), "lead"), "u0");
    assert_eq!(project_value(&example(), "status"), "ongoing");
    assert_eq!(
        property_patch("lead", "", 7),
        json!({"leadUserId":"","version":7})
    );
    assert_eq!(
        property_patch("startDate", "2027-01-01", 9),
        json!({"startDate":"2027-01-01","version":9})
    );
}
