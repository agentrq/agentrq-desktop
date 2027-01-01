// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Project and issue form fields and appearance controls.

use super::*;

pub(in crate::screens) fn form_label(p: &Page, label: &str) -> View {
    line(label.to_owned(), 12., 16., p.p.button).font_weight(FontWeight::BOLD)
}
pub(super) fn form_caption(p: &Page, label: &str, optional: bool) -> View {
    row()
        .gap(px(3.))
        .child(form_label(p, label))
        .when(optional, |d| {
            d.justify_between()
                .child(line("Optional", 11., 16., p.p.muted))
        })
        .when(label == "Name", |d| d.child(line("*", 12., 16., 0xfb2c36)))
}
pub(in crate::screens) fn form_footer(p: &Page, cx: &Ctx<Page>) -> View {
    let cancel = ui::forms::Action::Secondary.render(
        "project-cancel",
        "Cancel",
        p.p,
        p.busy,
        cx.listener(|p, _, _, cx| {
            p.set_mode("");
            cx.notify()
        }),
    );
    row()
        .flex_nowrap()
        .justify_end()
        .gap(px(12.))
        .py(px(12.))
        .px(px(20.))
        .border_t_1()
        .border_color(rgb(if p.dark { p.p.line } else { 0xf3f4f6 }))
        .bg(gpui::rgba(if p.dark { 0x09090b66 } else { 0xf9fafb99 }))
        .when(p.tight, |d| d.flex_col_reverse().gap(px(8.)).px(px(16.)))
        .child(cancel.when(p.tight, |d| d.w_full()))
}
/// The desktop can suggest a title offline, even without a local language model.
/// Keep the first descriptive line, skipping blank lines and Markdown markers.
pub(in crate::screens) fn issue_title(description: &str) -> Option<String> {
    if description.trim().chars().take(5).count() < 5 {
        return None;
    }
    let heading = description
        .lines()
        .map(|line| {
            line.trim()
                .trim_start_matches(['#', '>', '*', '-', ' '])
                .trim_end_matches('*')
                .trim()
        })
        .find(|s| s.chars().any(char::is_alphanumeric))?;
    let short = heading.split_once(". ").map_or(heading, |(first, _)| first);
    Some(short.chars().take(255).collect())
}
#[test]
fn issue_title_from_text() {
    assert_eq!(issue_title("abc"), None);
    assert_eq!(
        issue_title(" ----\n # **Set the date**\nMore"),
        Some("Set the date".into())
    );
    assert_eq!(issue_title("Check 2.3. More"), Some("Check 2.3".into()));
    assert_eq!(issue_title("# -- --\n>"), None);
    assert_eq!(issue_title(&"研".repeat(300)).unwrap().chars().count(), 255);
}
pub(in crate::screens) fn member_options(members: &[Value], empty: &str) -> Vec<(String, String)> {
    let mut options = Vec::with_capacity(members.len() + 1);
    options.push((String::new(), empty.into()));
    options.extend(
        members
            .iter()
            .map(|m| (s(&m["userId"]).into(), s(&m["name"]).into())),
    );
    options
}

pub(in crate::screens) fn label_options(values: &[&str]) -> Vec<(String, String)> {
    values.iter().map(|v| (v.to_string(), label(v))).collect()
}

pub(in crate::screens) fn properties(
    p: &mut Page,
    source: &Value,
    links: Option<View>,
    cx: &mut Ctx<Page>,
) -> View {
    let issue = links.is_some();
    let editing = !issue && source["id"].is_string();
    let mut b = col().gap(px(20.));
    let fields = if issue {
        &[("title", "Title")][..]
    } else {
        &[("name", "Name"), ("summary", "Summary")][..]
    };
    for &(key, label) in fields {
        let (field, conflict) =
            p.input_editor(key, label, s(&source[key]), ui::editor::Mode::Field, cx);
        let hint = match key {
            "name" => "Desktop sync",
            "summary" => "One line on what it delivers",
            _ => "What needs doing, or leave it to the description",
        };
        field.update(cx, |e, _| e.placeholder = Some(hint));
        b = b.child(
            col()
                .gap(px(6.))
                .child(form_caption(p, label, key == "summary"))
                .child(div().relative().child(field).when(
                    key == "title" && !source["id"].is_string(),
                    |d| {
                        d.when_some(issue_title(&p.value("description", cx)), |d, suggestion| {
                            d.child(
                                control(
                                    p,
                                    "generate-issue-title",
                                    "Generate title from description",
                                    cx,
                                    move |p, cx| {
                                        p.fields["title"]
                                            .update(cx, |e, cx| e.set_value(&suggestion, cx));
                                    },
                                )
                                .absolute()
                                .right(px(5.))
                                .top(px(5.))
                                .size(px(32.))
                                .justify_center()
                                .bg(rgb(if p.dark { 0x09090b } else { p.p.stage }))
                                .tooltip(ui::tooltip::title("Use the first line as the title"))
                                .child(project_glyph(p.p, "spark", "gray", 16.)),
                            )
                        })
                    },
                ))
                .when(conflict, |d| {
                    d.child(p.help(format!("Current server value · {}", s(&source[key]))))
                }),
        );
    }
    if issue || source["id"].is_string() {
        let rows = if !issue {
            8
        } else if source["id"].is_string() {
            10
        } else {
            5
        };
        let (field, conflict) = p.input_editor(
            "description",
            "Description",
            s(&source["description"]),
            ui::editor::Mode::TextArea(rows),
            cx,
        );
        field.update(cx, |e, _| {
            let new_issue = issue && !source["id"].is_string();
            let line = if new_issue { 20. } else { 21.125 };
            e.code_face = (!new_issue).then(ui::fonts::system_mono);
            e.placeholder = Some("Markdown");
            e.unframed();
            e.inline = Some(ui::editor::Inline {
                size: if new_issue { 14. } else { 13. },
                line,
                height: rows as f32 * line,
                weight: FontWeight::NORMAL,
            });
        });
        let ring = p.p.ring;
        b = b.child(
            col()
                .gap(px(6.))
                .child(form_caption(p, "Description", true))
                .child(
                    div()
                        .id("description-frame")
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(p.p.rail))
                        .bg(rgb(if p.dark { 0x09090b } else { p.p.stage }))
                        .in_focus(move |d| d.shadow(ui::theme::ring(ring, 2.)))
                        .child(field),
                )
                .when(editing, |d| {
                    d.child(
                        line("Markdown, as in a task's messages.", 11., 16.5, p.p.quiet).mt(px(6.)),
                    )
                }),
        );
        if conflict {
            b = b.child(p.help(format!(
                "Current server value · {}",
                s(&source["description"])
            )));
        }
    }
    if editing {
        return b.child(appearance(p, source, cx));
    }
    if let Some(links) = links {
        b = b.child(links.mt(px(6.)));
    }
    let mut props = row().items_start().gap(px(16.));
    for (key, options, default) in [
        ("status", STATUS, "backlog"),
        ("priority", PRIORITY, "none"),
    ] {
        if issue && key == "status" && !source["id"].is_string() {
            continue;
        }
        let current = source[key].as_str().unwrap_or(default);
        let options = options
            .iter()
            .copied()
            // Nothing is created archived, and an issue has no such status.
            .filter(|v| *v != "archived" || !issue && source["id"].is_string())
            .map(|v| (v.to_string(), label(v)))
            .collect();
        props = props.child(
            col()
                .flex_1()
                .min_w(px(114.))
                .gap(px(6.))
                .child(form_label(p, &label(key)))
                .child(crate::screens::team_project::form_choice(
                    p, key, current, options, cx,
                )),
        );
    }
    let key = if issue { "assignee" } else { "lead" };
    // A new project starts with you as its lead.
    if !issue && !source["id"].is_string() && !my_member(&p.data).is_empty() {
        let me = my_member(&p.data).to_owned();
        p.choices.entry("lead".into()).or_insert(me);
    }
    let people = member_options(
        list(&p.data["roster"]["members"]),
        if issue { "Unassigned" } else { "No lead" },
    );
    let person = col()
        .gap(px(6.))
        .min_w_0()
        .child(form_label(p, &label(key)))
        .child(crate::screens::team_project::form_choice(
            p,
            key,
            s(&source[key]["userId"]),
            people,
            cx,
        ));
    if issue && !source["id"].is_string() || !issue && !p.small {
        props = props.child(person.flex_1());
    } else {
        props = props.child(person.w_full());
    }
    if issue && !source["id"].is_string() && !p.compact {
        // Leave the last grid cell free under the parent selector.
        props = props.child(div().flex_1());
    }
    b = b.child(props.mt(px(if issue { -4. } else { 0. })));
    if issue {
        if source["id"].is_string() {
            b = b.child(day_field(
                p,
                "dueDate",
                "Due date",
                s(&source["dueDate"]),
                cx,
            ));
        }
        return b;
    }
    let mut dates = row().items_start().gap(px(16.)).mt(px(-4.));
    for (key, title) in [("startDate", "Start date"), ("targetDate", "Target date")] {
        dates = dates.child(day_field(p, key, title, "", cx).flex_1().min_w_0());
    }
    b.child(dates.when(!p.small, |d| d.child(div().flex_1())))
}
fn appearance(p: &mut Page, source: &Value, cx: &Ctx<Page>) -> View {
    let icons = [
        "stack", "desktop", "exchange", "book", "sync", "machine", "bolt", "globe", "target",
        "flask", "bug", "spark", "terminal", "chat",
    ];
    let colors = ["blue", "purple", "pink", "red", "sky", "gray"];
    let tone = p
        .choices
        .get("color")
        .map_or(s(&source["color"]), String::as_str);
    let mut groups = row().items_start().gap_x(px(32.)).gap_y(px(16.));
    for (key, items) in [("icon", icons.as_slice()), ("color", colors.as_slice())] {
        let chosen = p.choices.get(key).map_or(s(&source[key]), String::as_str);
        let mut chips = row().gap(px(4.));
        for &item in items {
            let selected = chosen == item || (chosen == "cube" && item == "stack");
            let chip = control(p, format!("{key}-{item}"), label(item), cx, move |p, _| {
                p.choices.insert(key.into(), item.into());
            })
            .role(Role::RadioButton)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .tooltip(ui::tooltip::title(label(item)))
            .size(px(32.))
            .justify_center()
            .border_1()
            .border_color(gpui::rgba(0))
            .when(selected, |d| {
                d.border_color(rgb(p.p.muted))
                    .bg(rgb(if p.dark { 0x27272a } else { 0xf9fafb }))
            });
            chips = chips.child(if key == "icon" {
                chip.child(project_glyph(p.p, item, tone, 16.))
            } else {
                chip.child(
                    div()
                        .size(px(14.))
                        .rounded_full()
                        .bg(rgb(project_color(p.p, item))),
                )
            });
        }
        groups = groups.child(
            col()
                .min_w_0()
                .gap(px(6.))
                .child(form_label(p, &label(key)))
                .child(chips),
        );
    }
    groups
}
