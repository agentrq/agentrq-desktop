// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV006 · Search projects and edit project and issue properties.
use super::account::*;
use gpui::{Focusable, FontWeight, KeyDownEvent, Role, div, rgb};
use ui::icons::icon;
pub(super) const STATUS: &[&str] = &[
    "backlog",
    "notstarted",
    "ongoing",
    "blocked",
    "completed",
    "rejected",
    "archived",
];
pub(super) const PRIORITY: &[&str] = &["urgent", "high", "medium", "low", "none"];
pub(super) fn people() -> Value {
    json!([{"name":"Kai Patel","userId":"u0"},{"name":"Ola Chen","userId":"u1"}])
}
pub(super) fn example() -> Value {
    json!({"id":"design","name":"Dashboard","summary":"Workspace overview and navigation","description":"Plan the next release.","priority":"high","status":"ongoing","version":1,"lead":people()[0],"working":{"people":people(),"total":2},"targetDate":"2027-01-24","counts":{"backlog":1,"notstarted":1,"ongoing":1,"blocked":1,"completed":2},"progress":{"completed":2,"total":6},"icon":"stack","color":"blue"})
}
fn examples() -> Vec<Value> {
    let mut out = vec![example()];
    for (name, status, priority) in [
        ("Field observations", "blocked", "medium"),
        ("Archive migration", "notstarted", "low"),
        ("Sensor calibration", "backlog", "none"),
    ] {
        let i = out.len();
        let mut project = example();
        project["id"] = json!(format!("p{i}"));
        project["name"] = json!(name);
        project["lead"] = people()[i % 2].clone();
        project["priority"] = json!(priority);
        project["status"] = json!(status);
        project["progress"]["completed"] = json!(2 + i);
        out.push(project);
    }
    out
}
pub(super) fn display_day(day: &str) -> String {
    format_day(day, chrono::Local::now().date_naive())
}
fn format_day(day: &str, today: NaiveDate) -> String {
    day.parse::<NaiveDate>()
        .map(|d| {
            d.format(if (d - today).num_days().abs() < 182 {
                "%b %-d"
            } else {
                "%b %-d, %Y"
            })
            .to_string()
        })
        .unwrap_or_default()
}
pub(super) fn target_title(day: &str) -> String {
    chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .map(|d| format!("Target {}", d.format("%a, %b %-d, %Y")))
        .unwrap_or_else(|_| "No target date".into())
}
pub(super) fn label(key: &str) -> String {
    match key {
        "notstarted" => "Not started".into(),
        "none" => "No priority".into(),
        _ => {
            let mut chars = key.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        }
    }
}
pub(super) fn project_icon(p: &Page, project: &Value, size: f32) -> gpui::Svg {
    target_icon(p.p, project, size)
}
pub(super) fn target_icon(p: ui::theme::Palette, project: &Value, size: f32) -> gpui::Svg {
    project_glyph(p, s(&project["icon"]), s(&project["color"]), size)
}
fn project_color(p: ui::theme::Palette, key: &str) -> u32 {
    let dark = p.stage == ui::theme::DARK.stage;
    match key {
        "purple" => {
            if dark {
                0xc27aff
            } else {
                0xad46ff
            }
        }
        "pink" => {
            if dark {
                0xfb64b6
            } else {
                0xf6339a
            }
        }
        "red" => {
            if dark {
                0xff6467
            } else {
                0xfb2c36
            }
        }
        "sky" => {
            if dark {
                0x00bcff
            } else {
                0x00a6f4
            }
        }
        "blue" => {
            if dark {
                0x51a2ff
            } else {
                0x2b7fff
            }
        }
        _ => p.quiet,
    }
}
fn project_glyph(p: ui::theme::Palette, key: &str, tone: &str, size: f32) -> gpui::Svg {
    let color = project_color(p, tone);
    let path = match key {
        "desktop" => "M3 4H21V16H3ZM12 16V21M7 21H17",
        "exchange" => "M4 8H20L16 4M20 8L16 12M20 16H4L8 12M4 16L8 20",
        "sync" => "M4 11A8 8 0 0 1 19 8M20 3V8H15M20 13A8 8 0 0 1 5 16M4 21V16H9",
        "machine" => "M3 3H21V11H3ZM3 13H21V21H3ZM7 7H7.1M7 17H7.1M14 7H18M14 17H18",
        "globe" => "M21 12A9 9 0 1 0 3 12A9 9 0 1 0 21 12M12 3Q4 12 12 21Q20 12 12 3M3 12H21",
        "flask" => "M9 3H15M10 3V9L4 21H20L14 9V3M7 16H17",
        "bug" => {
            "M7 10H17V15A5 5 0 0 1 7 15ZM9 8A3 3 0 0 1 15 8M12 10V20M7 13H3M17 13H21M7 17L4 20M17 17L20 20M7 10L4 6M17 10L20 6"
        }
        "spark" => "M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2Z",
        "chat" => "M3 4H21V17H11L6 21V17H3Z",
        "book" => "M3 5Q8 4 12 7Q16 4 21 5V19Q16 18 12 21Q8 18 3 19ZM12 7V21",
        "bolt" => "M14 2L5 14H12L10 22L19 10H12Z",
        "terminal" => "M4 4H20V20H4Z M8 9l3 3-3 3M14 15h3",
        "target" => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0 M8 12a4 4 0 1 0 8 0a4 4 0 1 0-8 0",
        _ => {
            "M2.57 7.29 12 2.57l9.43 4.72L12 12zM2.57 12 12 16.71 21.43 12M2.57 16.71 12 21.43l9.43-4.72"
        }
    };
    icon(
        &format!(r#"<path stroke-width="1.7" d="{path}"/>"#),
        size,
        color,
    )
}
pub(super) fn priority_mark(p: &Page, key: &str) -> View {
    let bars = match key {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        "urgent" => return div().child(icon(r##"<mask id="warning"><rect width="24" height="24" fill="white"/><path stroke-width="3.4" d="M12 8.5v3.5M12 17h.01"/></mask><path mask="url(#warning)" fill="black" d="M12 3 22 20H2Z"/>"##,14.,0xfb2c36)),
        _ => return div().child(icon(r#"<path stroke-width="1.7" d="M3.4 18h17.2"/>"#,14.,p.p.muted)),
    };
    let mut mark = col()
        .w(px(14.))
        .h(px(14.))
        .items_center()
        .justify_center()
        .gap(px(2.));
    for i in (0..3).rev() {
        mark = mark.child(
            div()
                .w(px(10.))
                .h(px(2.))
                .rounded(px(1.))
                .bg(rgb(if i < bars { p.p.button } else { p.p.line })),
        )
    }
    mark
}
pub(super) fn avatars(p: &Page, people: &Value, cx: &Ctx<Page>) -> View {
    let mut out = row().gap_0().pl(px(4.));
    for (i, person) in list(&people["people"]).iter().take(3).enumerate() {
        out = out.child(
            div()
                .id(("working", i))
                .child(p.avatar(person, 16., cx).ml(px(-4.))),
        );
    }
    if let Some(total) = people["total"].as_u64().filter(|n| *n > 3) {
        out = out.child(p.help(format!(" +{}", total - 3)))
    }
    out
}
pub(super) fn document(p: &Page, v: &Value, cx: &mut Ctx<Page>) -> View {
    let view = content::View::new(
        p.p,
        std::rc::Rc::new(|action, _, cx| {
            if let content::Action::Link(url) = action
                && url.starts_with("https://")
            {
                cx.open_url(&url)
            }
        }),
        cx,
    );
    content::Document::parse(s(v)).view(&view)
}
pub(super) fn form_label(p: &Page, label: &str) -> View {
    line(label.to_owned(), 12., 16., p.p.button).font_weight(FontWeight::BOLD)
}
fn form_caption(p: &Page, label: &str, optional: bool) -> View {
    row()
        .gap(px(3.))
        .child(form_label(p, label))
        .when(optional, |d| {
            d.justify_between()
                .child(line("Optional", 11., 16., p.p.muted))
        })
        .when(label == "Name", |d| d.child(line("*", 12., 16., 0xfb2c36)))
}
pub(super) fn form_footer(p: &Page, cx: &Ctx<Page>) -> View {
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
pub(super) fn issue_title(description: &str) -> Option<String> {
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
pub(super) fn properties(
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
        p.fields[key].update(cx, |e, _| e.placeholder = Some(hint));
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
        p.fields["description"].update(cx, |e, _| {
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
                .child(super::team_project::form_choice(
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
    let mut people = vec![(
        String::new(),
        if issue { "Unassigned" } else { "No lead" }.into(),
    )];
    for member in list(&p.data["roster"]["members"]) {
        people.push((s(&member["userId"]).into(), s(&member["name"]).into()));
    }
    let person = col()
        .gap(px(6.))
        .min_w_0()
        .child(form_label(p, &label(key)))
        .child(super::team_project::form_choice(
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
pub(super) fn dialog(p: &Page, title: &'static str, body: View, _cx: &Ctx<Page>) -> View {
    p.team_dialog.set(Some(title));
    col().gap(px(16.)).child(p.title(title)).child(body)
}
pub(super) fn large_dialog(
    p: &Page,
    title: &'static str,
    body: View,
    footer: View,
    cx: &Ctx<Page>,
) -> View {
    p.team_dialog.set(Some(title));
    let project = &p.data["detail"]["project"];
    let key = p
        .choices
        .get("icon")
        .map_or(s(&project["icon"]), String::as_str);
    let tone = p
        .choices
        .get("color")
        .map_or(s(&project["color"]), String::as_str);
    let mark = div()
        .size(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(rgb(if p.dark { 0x27272a } else { 0xf9fafb }))
        .border_1()
        .border_color(rgb(if p.dark { p.p.rail } else { 0xf3f4f6 }))
        .child(if title == "New issue" {
            status_mark(p, "backlog")
        } else {
            project_glyph(p.p, key, tone, 16.)
        });
    let close = control(p, "close-project-dialog", "Close", cx, dismiss)
        .absolute()
        .top(px(if p.tight { 30. } else { 34. }))
        .right(px(if p.tight { 16. } else { 20. }))
        .size(px(28.))
        .justify_center()
        .child(icon(
            r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#,
            16.,
            p.p.muted,
        ));
    col()
        .relative()
        .flex_none()
        .child(
            row()
                .flex_nowrap()
                .items_start()
                .gap(px(16.))
                .p(px(32.))
                .pb(px(28.))
                .when(p.tight, |d| {
                    d.flex_col().items_stretch().p(px(24.)).pt(px(28.))
                })
                .child(mark)
                .child(
                    col()
                        .gap(px(8.))
                        .min_w_0()
                        .when(!p.tight, |d| d.flex_1())
                        .child(line(title, 20., 32., p.p.ink).font_weight(FontWeight::BOLD))
                        .child(body),
                ),
        )
        .child(footer)
        .child(close)
}
pub(super) fn dismiss(p: &mut Page, _cx: &mut Ctx<Page>) {
    if p.mode == "invite-link" {
        p.mode.clear();
        p.reload_team();
        p.message.clear();
        return;
    }
    if !p.busy && p.choices.remove("menu").is_none() && p.choices.remove("calendar").is_none() {
        p.set_mode("");
    }
}

fn detail_result(result: client::api::Result<Value>) -> client::api::Result<Value> {
    match result {
        Err(Error::Http(404, _)) => Ok(Value::Null),
        other => other,
    }
}

#[test]
fn a_missing_detail_does_not_hide_an_outage_or_a_denied_request() {
    assert!(
        detail_result(Err(Error::Http(404, Value::Null)))
            .unwrap()
            .is_null()
    );
    assert!(detail_result(Err(Error::Timeout)).is_err());
    assert!(detail_result(Err(Error::Http(403, Value::Null))).is_err());
    assert_eq!(
        detail_result(Ok(json!({"version":2}))).unwrap()["version"],
        2
    );
}

pub(super) fn detail<
    F: std::future::Future<Output = client::api::Result<Value>> + Send + 'static,
>(
    p: &mut Page,
    kind: &str,
    demo: Value,
    request: impl FnOnce(Api, String) -> F + Send + 'static,
    cx: &mut Ctx<Page>,
) -> Result<Value, View> {
    let result = p.read(
        "detail",
        demo,
        move |api, account| async move { detail_result(request(api, account).await) },
        cx,
    );
    let panel = col()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .p(px(24.));
    match result {
        Some(data) if data[kind].is_object() => Ok(data),
        Some(_) => Err(panel
            .child(p.page_title(&format!("{} not found", label(kind))))
            .child(p.help("It was deleted, or it is not one of this team's."))
            .child(p.link(
                "Back to Projects",
                format!("/teams/{}/projects", p.segment(2)),
                cx,
            ))),
        None if !p.error.is_empty() => Err(panel
            .child(p.page_title(&format!("The {kind} didn't load")))
            .child(p.help(p.error.clone()))
            .child(p.button("Try again", cx, |p, _, _| p.error.clear()))),
        None => Err(p.wait(cx)),
    }
}

pub(super) fn patch(p: &Page, cx: &Ctx<Page>, source: &Value) -> Value {
    let mut patch = json!({});
    for key in [
        "name",
        "title",
        "description",
        "summary",
        "startDate",
        "targetDate",
        "dueDate",
        "milestoneId",
        "parentId",
        "projectId",
        "issueKey",
    ] {
        if p.fields.contains_key(key) {
            let value = p.value(key, cx);
            if !value.is_empty() || source.get(key).is_some() {
                patch[key] = json!(value)
            }
        }
    }
    for key in ["status", "priority", "lead", "assignee", "color", "icon"] {
        if let Some(value) = p.choices.get(key) {
            patch[match key {
                "lead" => "leadUserId",
                "assignee" => "assigneeUserId",
                _ => key,
            }] = json!(value)
        }
    }
    if source["version"].is_number() {
        patch["version"] = source["version"].clone()
    }
    patch
}
pub(super) fn my_member(data: &Value) -> &str {
    list(&data["roster"]["members"])
        .iter()
        .find(|m| m["you"] == true)
        .map(|m| s(&m["userId"]))
        .unwrap_or_default()
}
#[test]
fn team_membership_can_differ_from_the_signed_in_user() {
    let data = json!({"user":{"id":"personal"},"roster":{"members":[{"userId":"personal"},{"userId":"team-id","you":true}]}});
    assert_eq!(my_member(&data), "team-id");
    assert_eq!(my_member(&json!({"user":{"id":"personal"}})), "");
}
pub(super) fn roster(p: &mut Page, cx: &mut Ctx<Page>) -> bool {
    p.read(
        "roster",
        {
            let mut members = people();
            members[0]["you"] = json!(true);
            json!({"members":members})
        },
        request!(r::get_teams_team_id_members(&p.segment(2))),
        cx,
    )
    .is_some()
}
pub(super) fn append(page: &mut Value, key: &str, next: Value) {
    if let Some(items) = page[key].as_array_mut() {
        items.extend_from_slice(list(&next[key]))
    }
    page["nextCursor"] = next["nextCursor"].clone()
}
const GROUPS: &[(&str, &str)] = &[
    ("ongoing", "Ongoing"),
    ("blocked", "Blocked"),
    ("notstarted", "Not started"),
    ("backlog", "Backlog"),
    ("completed", "Completed"),
    ("rejected", "Rejected"),
    ("archived", "Archived"),
];

fn matches_project(project: &Value, filter: &str, words: &str) -> bool {
    let visible = match s(&project["status"]) {
        "archived" => filter == "archived",
        "completed" | "rejected" => filter == "all",
        _ => filter != "archived",
    };
    visible && (words.is_empty() || s(&project["name"]).to_lowercase().contains(words))
}

fn cap(caps: &Value) -> Option<String> {
    for (limit, count, kind, action) in [
        (
            "maxProjects",
            "projectCount",
            "",
            "Archived projects count too. Delete one the team no longer needs, or ask your server’s admin to raise the limit.",
        ),
        (
            "maxActiveProjects",
            "activeProjectCount",
            "active ",
            "Complete or archive one first, or ask your server’s admin to raise the limit.",
        ),
    ] {
        let n = caps[limit].as_u64().unwrap_or_default();
        if n > 0 && caps[count].as_u64().unwrap_or_default() >= n {
            let plural = if n == 1 { "" } else { "s" };
            return Some(format!(
                "This team has reached its limit of {n} {kind}project{plural}. {action}"
            ));
        }
    }
    None
}

pub(super) async fn projects(
    api: Api,
    account: String,
    team: String,
) -> client::api::Result<Value> {
    let statuses = GROUPS
        .iter()
        .map(|(key, _)| *key)
        .collect::<Vec<_>>()
        .join(",");
    let mut result = json!({"projects":[]});
    let mut seen = std::collections::HashSet::new();
    loop {
        let cursor = s(&result["nextCursor"]);
        if !seen.insert(cursor.to_owned()) {
            return Err(Error::Invalid("repeated project cursor"));
        }
        let request = r::get_teams_team_projects(&team)
            .query("status", &statuses)
            .query("limit", 50)
            .query("cursor", cursor);
        let request = if account.is_empty() {
            request
        } else {
            request.account(&account)
        };
        let next = serde_json::to_value(request.send(&api).await?)?;
        if next["caps"].is_object() {
            result["caps"] = next["caps"].clone();
        }
        append(&mut result, "projects", next);
        if s(&result["nextCursor"]).is_empty() {
            return Ok(result);
        }
    }
}

// Project and issue states share a hexagonal silhouette. Draw in the
// standard 24-unit icon space, with a one-pixel outline at 14 px.
pub(super) fn status_mark(p: &Page, status: &str) -> gpui::Svg {
    let (shape, ink) = match status {
        "ongoing" => (r#"<path fill="black" d="M10 9v6l5-3z"/>"#, 0x00c950),
        "blocked" => (r#"<path stroke-width="3" d="M8 12h8"/>"#, 0xfb2c36),
        "notstarted" => ("", p.p.muted),
        "completed" => (
            r#"<path stroke-width="2.5" d="m7.5 12 3 3 6-6"/>"#,
            0x00c950,
        ),
        "archived" => (r#"<path d="M3 6h18M10 10h4"/>"#, p.p.muted),
        "rejected" => (
            r#"<path stroke-width="2.5" d="m9 9 6 6m0-6-6 6"/>"#,
            if p.dark { 0xcc2e39 } else { 0xff6467 },
        ),
        _ => {
            return icon(
                r#"<path stroke-width="1.75" d="M2.5 6v12l9.5 4 9.5-4V6"/>"#,
                14.,
                p.p.muted,
            );
        }
    };
    let frame = r#"<path stroke-width="1.75" d="m12 2 9.5 4v12L12 22l-9.5-4V6z"/>"#;
    if matches!(status, "blocked" | "completed") {
        let solid = r#"<path stroke-linejoin="round" stroke-width="1.75" fill="black" d="m12 2 9.5 4v12L12 22l-9.5-4V6z"/>"#;
        let mask = format!(
            r##"<mask id="project"><rect width="24" height="24" fill="white" stroke="none"/>{shape}</mask><g mask="url(#project)">{solid}</g>"##
        );
        return icon(&mask, 14., ink);
    }
    icon(&format!("{frame}{shape}"), 14., ink)
}

pub(super) fn totals(project: &Value) -> (u64, u64, u64) {
    let counts = &project["counts"];
    let progress = &project["progress"];
    let done = progress["completed"]
        .as_u64()
        .or_else(|| counts["completed"].as_u64())
        .unwrap_or(0);
    let total = progress["total"].as_u64().unwrap_or_else(|| {
        counts
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| *key != "rejected")
            .filter_map(|(_, n)| n.as_u64())
            .sum()
    });
    let rejected = progress["rejected"]
        .as_u64()
        .or_else(|| counts["rejected"].as_u64())
        .unwrap_or(0);
    (done, total, rejected)
}
#[test]
fn progress_excludes_rejected_and_respects_server_summary() {
    assert_eq!(totals(&Value::Null), (0, 0, 0));
    let mut project = json!({"counts":{"completed":3,"blocked":1,"backlog":1,"rejected":2}});
    assert_eq!(totals(&project), (3, 5, 2));
    project["progress"] = json!({"completed":6,"total":7,"rejected":3});
    assert_eq!(totals(&project), (6, 7, 3));
}
pub(super) fn meter(p: &Page, done: u64, total: u64) -> View {
    div()
        .flex_1()
        .h(px(4.))
        .bg(rgb(if p.dark { 0x3f3f46 } else { p.p.line }))
        .rounded_full()
        .child(
            div()
                .w(gpui::relative(done.min(total) as f32 / total.max(1) as f32))
                .h_full()
                .bg(rgb(if p.dark { 0xaec477 } else { p.p.quiet }))
                .rounded_full(),
        )
}
pub(super) const PENCIL: &str =
    r#"<path stroke-width="1.8" d="M3 21L4 16L17 3L21 7L8 20ZM14 6L18 10"/>"#;
pub(super) const TRASH: &str =
    r#"<path stroke-width="1.8" d="M3 6H21M9 6V3H15V6M6 6L7 21H17L18 6M10 10V17M14 10V17"/>"#;
pub(super) fn header_action(
    p: &Page,
    title: &str,
    svg: &str,
    group: &'static str,
    cx: &Ctx<Page>,
    act: impl Fn(&mut Page, &mut Ctx<Page>) + 'static,
) -> gpui::Stateful<View> {
    control(p, title.to_string(), title, cx, act)
        .tooltip(ui::tooltip::title(title.to_string()))
        .size(px(24.))
        .justify_center()
        .opacity(0.)
        .group_hover(group, |d| d.opacity(1.))
        .focus_visible(|d| d.opacity(1.))
        .child(icon(svg, 16., p.p.quiet))
}
fn project_row(
    p: &Page,
    project: &Value,
    wide: bool,
    focus: &gpui::FocusHandle,
    cx: &Ctx<Page>,
) -> View {
    let name = s(&project["name"]);
    let path = format!("/teams/{}/projects/{}", p.segment(2), s(&project["id"]));
    let open = path.clone();
    let (done, total, rejected) = totals(project);
    let fraction = done.min(total) as f32 / total.max(1) as f32;
    let palette = p.p.on(ui::theme::Interaction::ProjectRow);
    let (fill, alpha) = palette.hover_layer();
    let lead = s(&project["lead"]["name"]);
    div().child(
        div()
            .id(path.clone())
            .role(Role::Button)
            .aria_label(name.to_owned())
            .tooltip(ui::tooltip::title(name.to_owned()))
            .track_focus(focus)
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .h(px(40.))
            .gap(px(12.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|s| s)
            .child(ui::motion::control(palette, 6.))
            .focus_visible(move |d| d.bg(rgb(fill).alpha(alpha)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .child(status_mark(p, s(&project["status"])).flex_none())
                    .child(project_icon(p, project, 14.).flex_none())
                    .child(
                        line(name.to_owned(), 13., 20., p.p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .min_w_0()
                            .truncate(),
                    ),
            )
            .when(wide, |d| {
                d.child(
                    row()
                        .justify_center()
                        .w(px(56.))
                        .child(priority_mark(p, s(&project["priority"]))),
                )
            })
            .child(
                row()
                    .justify_center()
                    .w(px(if wide { 40. } else { 24. }))
                    .when(!lead.is_empty(), |d| {
                        d.child(
                            p.avatar(&project["lead"], 16., cx)
                                .tooltip(ui::tooltip::title(format!("Lead: {lead}"))),
                        )
                    }),
            )
            .when(wide, |d| {
                d.child(avatars(p, &project["working"], cx).w(px(64.)))
                    .child(
                        p.help(display_day(s(&project["targetDate"])))
                            .id("project-target")
                            .tooltip(ui::tooltip::title(target_title(s(&project["targetDate"]))))
                            .w(px(96.))
                            .text_right(),
                    )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .w(px(if wide { 176. } else { 80. }))
                    .when(wide, |d| d.pl(px(12.)))
                    .child(
                        div()
                            .flex_1()
                            .id("completion")
                            .role(Role::ProgressIndicator)
                            .aria_label(format!(
                                "{done} of {total} issues completed, {rejected} rejected"
                            ))
                            .aria_min_numeric_value(0.)
                            .aria_max_numeric_value(total as f64)
                            .aria_numeric_value(done as f64)
                            .h(px(4.))
                            .bg(rgb(if p.dark { 0x3f3f46 } else { p.p.line }))
                            .rounded_full()
                            .child(ui::motion::Progress(
                                "project-progress".into(),
                                fraction,
                                if p.dark { 0xaec477 } else { p.p.quiet },
                            )),
                    )
                    .child(
                        line(format!("{done} / {total}"), 11., 16., p.p.quiet)
                            .text_right()
                            .min_w(px(44.)),
                    ),
            )
            .on_key_down(cx.listener(move |p, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    p.go(&open, cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |p, _, _, cx| p.go(&path, cx))),
    )
}

fn project_list(p: &mut Page, projects: &[Value], cx: &mut Ctx<Page>) -> View {
    let wide = !p.compact;
    let mut body = col();
    let header = div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(p.page_title("Projects"))
                .child(
                    p.help("What the team is building, and how far each has come.")
                        .mt(px(2.))
                        .truncate(),
                ),
        )
        .child(
            div()
                .id("new-project")
                .focusable()
                .tab_stop(true)
                .role(Role::Button)
                .aria_label("New project")
                .tooltip(ui::tooltip::title(
                    if cap(&p.data["projects"]["caps"]).is_some() {
                        "Project limit reached"
                    } else {
                        "New project"
                    },
                ))
                .cursor_pointer()
                .h(px(32.))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(if p.small { 8. } else { 10. }))
                .rounded(px(4.))
                .bg(rgb(if p.dark { 0xffffff } else { 0x101828 }))
                .shadow(ui::theme::shadow_sm())
                .when(!p.small, |d| d.w(px(130.)).justify_center())
                .child(icon(ui::icons::ADD, 16., p.p.stage))
                .when(!p.small, |d| {
                    d.child(ui::rows::tracked(
                        "NEW PROJECT",
                        10.,
                        1.,
                        p.p.stage,
                        FontWeight::BOLD,
                    ))
                })
                .on_click(cx.listener(|p, _, _, cx| {
                    p.set_mode("create");
                    cx.notify()
                })),
        );
    if projects.is_empty() {
        let empty=body.items_center().py(px(64.)).gap(px(12.))
            .child(icon(r#"<path d="M2 8 12 3 22 8 12 13ZM2 12l10 5 10-5M2 16l10 5 10-5"/>"#,48.,p.p.rail))
            .child(line("A project gathers the team's work towards one goal: its milestones, links and the workspaces working on it, with its progress in one place.",13.,19.5,if p.dark{0xd4d4d8}else{0x4a5565}).max_w(px(384.)).text_center())
            .child(p.choose("New project","create",cx).mt(px(8.)));
        return p.with_header(header, empty);
    }
    let first = !p.fields.contains_key("q");
    let q = p.choices.get("q").cloned().unwrap_or_default();
    p.field("q", "Search", &q, cx);
    let search = p.fields["q"].clone();
    if first {
        search.update(cx, |e, _| {
            e.inline = Some(ui::editor::Inline {
                size: 12.,
                line: 16.,
                height: 30.,
                weight: FontWeight::NORMAL,
            })
        });
        cx.subscribe(&search, |p, e, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                p.choices.insert("q".into(), e.read(cx).value().to_owned());
                cx.notify();
            }
        })
        .detach();
    }
    let words = p.value("q", cx).to_lowercase();
    let filter = p
        .choices
        .get("filter:projects")
        .map_or("active", String::as_str);
    let mut bar = div()
        .id("project-filter")
        .role(Role::RadioGroup)
        .aria_label("Projects")
        .flex()
        .h(px(32.))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.))
        .p(px(4.))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }));
    for (key, label) in [
        ("active", "Active"),
        ("all", "All"),
        ("archived", "Archived"),
    ] {
        let active = filter == key;
        bar = bar.child(
            div()
                .id(key)
                .role(Role::RadioButton)
                .aria_toggled(if active {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .aria_label(label)
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .flex()
                .justify_center()
                .items_center()
                .w(px(if key == "all" {
                    56.
                } else if key == "archived" {
                    85.
                } else {
                    72.
                }))
                .rounded(px(6.))
                .when(active, |d| {
                    d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(
                    line(label, 10., 15., if active { p.p.ink } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.choices.insert("filter:projects".into(), key.into());
                    cx.notify()
                })),
        )
    }
    body = body.child(
        row()
            .flex_nowrap()
            .justify_between()
            .mb(px(16.))
            .child(bar.flex_none())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .bg(rgb(p.p.stage))
                    .min_w_0()
                    .w(px(if wide { 224. } else { 144. }))
                    .h(px(32.))
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .rounded(px(8.))
                    .child(icon(ui::icons::SEARCH, 14., p.p.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .relative()
                            .child(search.clone())
                            .when(search.read(cx).value().is_empty(), |d| {
                                d.child(
                                    line("Search", 12., 16., p.p.muted)
                                        .absolute()
                                        .top(px(7.))
                                        .left(px(0.)),
                                )
                            }),
                    ),
            ),
    );
    if wide {
        let caption = |label| line(label, 11., 16., p.p.muted);
        body = body.child(
            row()
                .gap(px(12.))
                .h(px(24.))
                .child(caption("Name").flex_1())
                .child(caption("Priority").w(px(56.)).text_center())
                .child(caption("Lead").w(px(40.)).text_center())
                .child(caption("Working").w(px(64.)).pl(px(4.)))
                .child(caption("Target").w(px(96.)).text_right())
                .child(caption("Progress").w(px(176.)).pl(px(12.))),
        );
    }
    let mut shown = 0;
    let mut handles = Vec::new();
    for &(key, label) in GROUPS {
        let group: Vec<_> = projects
            .iter()
            .filter(|pr| pr["status"] == key && matches_project(pr, filter, &words))
            .collect();
        if group.is_empty() {
            continue;
        }
        shown += group.len();
        body = body.child(
            row()
                .mt(px(12.))
                .h(px(32.))
                .child(status_mark(p, key))
                .child(line(label, 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
                .child(p.help(group.len().to_string())),
        );
        for pr in group {
            let focus = p
                .issue_handles
                .entry(format!("project-{}", s(&pr["id"])))
                .or_insert_with(|| cx.focus_handle().tab_stop(true))
                .clone();
            body = body.child(project_row(p, pr, wide, &focus, cx));
            handles.push(focus);
        }
    }
    if shown == 0 {
        body = body.child(
            p.help(if !words.is_empty() {
                "No project matches."
            } else if filter == "archived" {
                "Nothing archived."
            } else {
                "Every project is done or archived."
            })
            .py(px(24.)),
        )
    }
    p.with_header(header, body)
        .capture_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
            let focus = search.focus_handle(cx);
            let typing = focus.is_focused(w);
            match e.keystroke.key.as_str() {
                "escape" if typing && !search.read(cx).value().is_empty() => {
                    search.update(cx, |e, cx| e.set_value("", cx));
                    p.choices.remove("q");
                    cx.notify()
                }
                "escape" if typing => w.blur(cx),
                "escape" | "/" if !typing => w.focus(&focus, cx),
                "down" | "up"
                    if !handles.is_empty()
                        && p.mode.is_empty()
                        && e.keystroke.modifiers == gpui::Modifiers::default() =>
                {
                    let at = handles.iter().position(|h| h.is_focused(w));
                    let next = match (e.keystroke.key.as_str(), at) {
                        ("down", None) if typing => &handles[0],
                        ("down", Some(i)) => &handles[(i + 1).min(handles.len() - 1)],
                        ("up", Some(0)) => &focus,
                        ("up", Some(i)) => &handles[i - 1],
                        _ => return,
                    };
                    w.focus(next, cx);
                }
                "c" if !typing
                    && !e.keystroke.modifiers.control
                    && !e.keystroke.modifiers.platform =>
                {
                    p.set_mode("create");
                    cx.notify()
                }
                _ => return,
            }
            cx.stop_propagation();
        }))
}

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let id = team.clone();
    let Some(data) = p.read(
        "projects",
        json!({"projects":examples()}),
        move |api, account| projects(api, account, id),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col().gap(px(16.));
    if p.mode == "create" {
        if let Some(reason) = cap(&data["caps"]) {
            return dialog(
                p,
                "Project limit reached",
                col()
                    .gap(px(16.))
                    .child(p.help(reason))
                    .child(p.choose("Close", "", cx)),
                cx,
            );
        }
        if !roster(p, cx) {
            return p.wait(cx);
        }
        let Some(keys) = p.read(
            "key",
            json!({"issueKey":"DES"}),
            request!(r::get_teams_team_issue_key(&team)),
            cx,
        ) else {
            return p.wait(cx);
        };

        if s(&keys["issueKey"]).is_empty() {
            let Some(info) = p.read(
                "team",
                Value::Null,
                request!(r::get_teams_team_id(&team)),
                cx,
            ) else {
                return p.wait(cx);
            };
            let key = super::team_settings::suggest_key(s(&info["name"]));
            b = b
                .child(p.field("issueKey", "Your team’s issue key", &key, cx))
                .child(p.help(format!("3 capital letters, used in every issue’s identifier, like {}-1. It can never be changed.",match p.value("issueKey",cx).as_str(){""=>"ABC",key=>key})))
        }
        b = b.child(properties(p, &Value::Null, None, cx));
        let footer = form_footer(p, cx).child(p.project_action("Create project", cx, |p, cx| {
            if p.required("name", cx).is_none() {
                return;
            }
            let mut fields = patch(p, cx, &Value::Null);
            if p.fields.contains_key("issueKey") {
                let key = p.value("issueKey", cx).to_ascii_uppercase();
                if key.len() != 3 || !key.bytes().all(|b| b.is_ascii_uppercase()) {
                    p.error = "Use three capital letters for the issue key.".into();
                    return;
                }
                fields["issueKey"] = json!(key);
            }
            p.run(
                request!(
                    r::post_teams_team_projects(&p.segment(2), &Default::default()).json(&fields)
                ),
                |p, v, cx| {
                    p.go(
                        &format!(
                            "/teams/{}/projects/{}",
                            p.segment(2),
                            s(&v["project"]["id"])
                        ),
                        cx,
                    );
                    p.notify(format!("{} created", s(&v["project"]["name"])), cx);
                },
                cx,
            )
        }));
        large_dialog(p, "New project", b, footer, cx)
    } else {
        project_list(p, list(&data["projects"]), cx)
    }
}
#[test]
fn last_page() {
    let mut v = json!({"projects":[1],"nextCursor":"two"});
    append(&mut v, "projects", json!({"projects":[2]}));
    assert_eq!(v["projects"], json!([1, 2]));
    assert!(s(&v["nextCursor"]).is_empty())
}

#[test]
fn filters_search_and_limits() {
    for &(key, _) in GROUPS {
        let pr = json!({"name":"Ångström Project","status":key});
        assert_eq!(
            matches_project(&pr, "active", "ångström"),
            matches!(key, "ongoing" | "blocked" | "notstarted" | "backlog")
        );
        assert_eq!(matches_project(&pr, "all", "project"), key != "archived");
        assert_eq!(matches_project(&pr, "archived", ""), key == "archived");
        assert!(!matches_project(&pr, "all", "unrelated"));
    }
    assert!(cap(&json!({"maxProjects":0,"projectCount":7})).is_none());
    assert!(
        cap(&json!({"maxProjects":1,"projectCount":1}))
            .unwrap()
            .contains("1 project.")
    );
    assert!(
        cap(&json!({"maxActiveProjects":2,"activeProjectCount":3}))
            .unwrap()
            .contains("2 active projects.")
    );
}

pub(super) fn control(
    p: &Page,
    id: impl Into<gpui::ElementId>,
    title: impl Into<String>,
    cx: &Ctx<Page>,
    act: impl Fn(&mut Page, &mut Ctx<Page>) + 'static,
) -> gpui::Stateful<View> {
    let hover = if p.dark { 0x27272a } else { 0xf3f4f6 };
    let ring = p.p.ring;
    let title = title.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(6.))
        .hover(move |d| d.bg(rgb(hover)))
        .focus_visible(move |d| d.shadow(ui::theme::ring(ring, 2.)))
        .on_click(cx.listener(move |p, _, _, cx| {
            if !p.busy {
                act(p, cx);
                cx.notify()
            }
        }))
}
pub(super) fn secondary(p: &Page, title: &str, mode: &str, cx: &Ctx<Page>) -> View {
    let target = mode.to_owned();
    div().child(
        control(p, format!("action-{mode}"), title, cx, move |p, _| {
            p.set_mode(&target)
        })
        .h(px(32.))
        .when(title.starts_with('+'), |d| {
            d.gap(px(6.)).child(icon(ui::icons::ADD, 14., p.p.quiet))
        })
        .child(line(
            title.trim_start_matches('+').trim().to_owned(),
            12.,
            16.,
            p.p.quiet,
        )),
    )
}
pub(super) fn section_title(p: &Page, title: &str, count: usize) -> View {
    row()
        .gap(px(3.))
        .child(line(title.to_owned(), 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
        .child(line(count.to_string(), 12., 16., p.p.muted))
}
pub(super) fn primary(p: &Page, title: &str, mode: &'static str, cx: &Ctx<Page>) -> View {
    let compact =
        mode == "issue" && (p.small || p.project_layout == super::team_project::Layout::Phone);
    div().child(
        control(p, format!("primary-{mode}"), title, cx, move |p, _| {
            p.set_mode(mode)
        })
        .when(mode == "issue", |d| {
            d.tooltip(ui::tooltip::title("New issue (C)"))
        })
        .h(px(32.))
        .flex_none()
        .px(px(if compact { 8. } else { 12. }))
        .rounded(px(4.))
        .bg(rgb(if p.dark { 0xffffff } else { 0x101828 }))
        .child(icon(ui::icons::ADD, 16., p.p.stage))
        .when(!compact, |d| {
            d.child(ui::rows::tracked(
                &title.to_uppercase(),
                10.,
                1.,
                p.p.stage,
                FontWeight::BOLD,
            ))
        }),
    )
}
#[test]
fn project_days_and_status_labels() {
    assert_eq!(target_title("2027-01-15"), "Target Fri, Jan 15, 2027");
    assert_eq!(target_title(""), "No target date");
    assert_eq!(target_title("2027-02-29"), "No target date");
    let now = "2027-01-04".parse().unwrap();
    assert_eq!(format_day("2027-01-04", now), "Jan 4");
    assert_eq!(format_day("2027-07-04", now), "Jul 4");
    assert_eq!(format_day("2027-07-05", now), "Jul 5, 2027");
    assert_eq!(format_day("2026-07-06", now), "Jul 6, 2026");
    assert_eq!(display_day("2027-02-29"), "");
    assert_eq!(label("notstarted"), "Not started");
    assert_eq!(label("high"), "High");
    assert_eq!(label("none"), "No priority");
}

use chrono::{Datelike, Days, Months, NaiveDate};

fn move_day(day: NaiveDate, key: &str) -> Option<NaiveDate> {
    match key {
        "left" => day.checked_sub_days(Days::new(1)),
        "right" => day.checked_add_days(Days::new(1)),
        "up" => day.checked_sub_days(Days::new(7)),
        "down" => day.checked_add_days(Days::new(7)),
        "pageup" => day.checked_sub_months(Months::new(1)),
        "pagedown" => day.checked_add_months(Months::new(1)),
        "home" => day.checked_sub_days(Days::new(day.weekday().num_days_from_monday() as u64)),
        "end" => day.checked_add_days(Days::new(6 - day.weekday().num_days_from_monday() as u64)),
        _ => None,
    }
}
fn set_day(p: &mut Page, key: &str, value: &str, cx: &mut Ctx<Page>) {
    if p.mode == "create"
        && matches!(key, "startDate" | "targetDate")
        && !allowed_day(
            &json!({"startDate":p.value("startDate",cx),"targetDate":p.value("targetDate",cx)}),
            key,
            value,
        )
    {
        p.error = "Target date cannot be before the start date.".into();
        return;
    }
    if let Some(version) = p.choices.get("day-version").and_then(|v| v.parse().ok()) {
        if !allowed_day(&p.data["detail"]["project"], key, value) {
            return;
        }
        super::team_project::save_property(p, key, value, version, cx);
        p.choices.remove("day-version");
    } else if let Some(field) = p.fields.get(key) {
        field.update(cx, |e, cx| e.set_value(value, cx));
    }
    p.choices.remove("calendar");
    p.choices.remove("cursor");
    cx.notify()
}
pub(super) fn day_field(
    p: &mut Page,
    key: &'static str,
    title: &str,
    value: &str,
    cx: &mut Ctx<Page>,
) -> View {
    date_control(p, key, title, value, None, cx)
}

fn allowed_day(project: &Value, key: &str, day: &str) -> bool {
    let (start, end) = if key == "startDate" {
        (day, s(&project["targetDate"]))
    } else {
        (s(&project["startDate"]), day)
    };
    start.is_empty() || end.is_empty() || start <= end
}
#[test]
fn project_dates_allow_same_day_and_clearing_but_never_invert() {
    let v = json!({"startDate":"2027-01-05","targetDate":"2027-01-10"});
    for (key, date, ok) in [
        ("startDate", "2027-01-11", false),
        ("startDate", "2027-01-10", true),
        ("targetDate", "2027-01-04", false),
        ("targetDate", "2027-01-05", true),
        ("startDate", "", true),
        ("targetDate", "", true),
    ] {
        assert_eq!(allowed_day(&v, key, date), ok)
    }
    assert!(allowed_day(&Value::Null, "startDate", "2027-05-01"));
}
pub(super) fn project_day(
    p: &mut Page,
    key: &'static str,
    title: &str,
    project: &Value,
    cx: &mut Ctx<Page>,
) -> View {
    date_control(
        p,
        key,
        title,
        s(&project[key]),
        project["version"].as_i64(),
        cx,
    )
}

fn date_control(
    p: &mut Page,
    key: &'static str,
    title: &str,
    value: &str,
    version: Option<i64>,
    cx: &mut Ctx<Page>,
) -> View {
    // The day button owns keyboard entry. The same draft value feeds the save as the other fields.
    let inline = version.is_some();
    let current = if inline {
        value.to_owned()
    } else {
        let _ = p.field(key, title, value, cx);
        p.value(key, cx)
    };
    let open = p.choices.get("calendar").is_some_and(|k| k == key);
    let selected = current.parse::<NaiveDate>().ok();
    let today = chrono::Local::now().date_naive();
    let day = p
        .choices
        .get("cursor")
        .and_then(|v| v.parse::<NaiveDate>().ok())
        .or(selected)
        .unwrap_or(today);
    let caption = selected.map_or_else(|| title.to_owned(), |d| d.format("%b %-d, %Y").to_string());
    let project_form = !inline && matches!(key, "targetDate" | "startDate");
    let trigger = control(
        p,
        format!("date-{key}"),
        format!(
            "{title}: {}",
            if selected.is_some() {
                caption.as_str()
            } else {
                "none"
            }
        ),
        cx,
        move |p, _| {
            p.choices.remove("cursor");
            if open {
                p.choices.remove("calendar");
            } else {
                p.project_menu = None;
                p.choices.remove("day-version");
                if let Some(version) = version {
                    p.choices.insert("day-version".into(), version.to_string());
                }
                p.choices.remove("menu");
                p.choices.insert("calendar".into(), key.into());
            }
        },
    )
    .aria_expanded(open)
    .when(inline, |d| {
        let late = key == "targetDate"
            && selected.is_some_and(|v| v < today)
            && STATUS[..4].contains(&s(&p.data["detail"]["project"]["status"]));
        let ink = if late {
            if p.dark { 0xff6467 } else { 0xe7000b }
        } else if selected.is_none() {
            p.p.muted
        } else if p.dark {
            0xd4d4d8
        } else {
            0x364153
        };
        let text = if selected.is_none() {
            title.trim_end_matches(" date").to_owned()
        } else {
            display_day(&current)
        };
        let tip = selected.map_or_else(
            || title.to_owned(),
            |v| {
                format!(
                    "{title}: {}{}",
                    if v == today { "today, " } else { "" },
                    v.format("%a, %b %-d, %Y")
                )
            },
        );
        d.h(px(28.))
            .mx(px(-2.))
            .px(px(6.))
            .tooltip(ui::tooltip::title(tip))
            .child(line(text, 12., 16., ink).font(ui::theme::tabular(400)))
    })
    .when(project_form, |d| {
        d.h(px(44.))
            .w_full()
            .px(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(p.p.rail))
            .bg(rgb(if p.dark { 0x09090b } else { p.p.stage }))
            .when(selected.is_some(), |d| {
                d.child(line(caption.clone(), 14., 20., p.p.ink))
            })
    })
    .when(!inline && !project_form, |d| {
        d.h(px(38.))
            .w_full()
            .px(px(10.))
            .border_1()
            .border_color(rgb(p.p.line))
            .child(icon(
                r#"<path stroke-width="1.75" d="M3 5h18v16H3zM3 10h18M8 3v4m8-4v4"/>"#,
                16.,
                p.p.quiet,
            ))
            .child(line(
                caption,
                13.,
                18.,
                if selected.is_some() {
                    p.p.ink
                } else {
                    p.p.muted
                },
            ))
    })
    .on_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
        if !open && matches!(e.keystroke.key.as_str(), "delete" | "backspace") {
            if let Some(version) = version {
                super::team_project::save_property(p, key, "", version, cx)
            } else {
                set_day(p, key, "", cx)
            }
            cx.stop_propagation();
        }
    }));
    let limits = if project_form {
        json!({"startDate":p.value("startDate",cx),"targetDate":p.value("targetDate",cx)})
    } else {
        Value::Null
    };
    let mut body = col()
        .when(project_form, |d| {
            d.gap(px(6.)).child(form_caption(p, title, true))
        })
        .when(!inline && !project_form, |d| {
            d.gap(px(6.)).child(p.heading(title))
        })
        .child(trigger);
    if !open {
        return body;
    }
    let mut head = row().justify_between();
    for (direction, name) in [("pageup", "Previous month"), ("pagedown", "Next month")] {
        if direction == "pagedown" {
            head = head.child(p.heading(day.format("%B %Y").to_string()))
        }
        head = head.child(
            control(p, direction, name, cx, move |p, _| {
                if let Some(next) = move_day(day, direction) {
                    p.choices.insert("cursor".into(), next.to_string());
                }
            })
            .size(px(28.))
            .justify_center()
            .child(if direction == "pageup" { "‹" } else { "›" }),
        )
    }
    let first = day.with_day(1).unwrap();
    let start = move_day(first, "home").unwrap_or(first);
    let mut calendar = col()
        .p(px(10.))
        .gap(px(2.))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.))
        .w(px(246.))
        .child(head);
    let mut days = row().gap_0();
    for name in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
        days = days.child(p.help(name).text_center().w(px(32.)))
    }
    calendar = calendar.child(days);
    for week in 0..6 {
        let mut days = row().gap_0().flex_nowrap();
        for n in 0..7 {
            let Some(date) = start.checked_add_days(Days::new(week * 7 + n)) else {
                continue;
            };
            if (inline && !allowed_day(&p.data["detail"]["project"], key, &date.to_string()))
                || (project_form && !allowed_day(&limits, key, &date.to_string()))
            {
                days = days.child(
                    p.help(date.day().to_string())
                        .opacity(0.4)
                        .text_center()
                        .w(px(32.))
                        .h(px(28.))
                        .pt(px(6.)),
                );
                continue;
            }
            let active = date == day;
            let color = if active {
                p.p.stage
            } else if date.month() == day.month() {
                p.p.ink
            } else {
                p.p.muted
            };
            days = days.child(
                control(
                    p,
                    format!("day-{date}"),
                    date.to_string(),
                    cx,
                    move |p, cx| set_day(p, key, &date.to_string(), cx),
                )
                .tab_stop(active)
                .aria_selected(selected == Some(date))
                .w(px(32.))
                .h(px(28.))
                .justify_center()
                .when(active, |d| d.bg(rgb(p.p.accent)))
                .when(date == today, |d| d.border_1().border_color(rgb(p.p.quiet)))
                .child(line(date.day().to_string(), 12., 16., color)),
            );
        }
        calendar = calendar.child(days);
    }
    let popup = calendar
        .id("calendar")
        .mt(px(if inline { 36. } else { 66. }))
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.choices.remove("calendar");
            p.choices.remove("day-version");
            cx.notify()
        }))
        .role(Role::Group)
        .aria_label(title.to_owned())
        .bg(rgb(p.p.stage))
        .shadow_lg()
        .occlude()
        .child(
            row()
                .justify_between()
                .child(
                    control(p, "today", "Today", cx, move |p, cx| {
                        set_day(p, key, &today.to_string(), cx)
                    })
                    .child(p.help("Today")),
                )
                .child(
                    control(p, "clear-day", "Clear", cx, move |p, cx| {
                        set_day(p, key, "", cx)
                    })
                    .child(p.help("Clear")),
                ),
        );
    body = body.child(gpui::deferred(
        gpui::anchored().snap_to_window().child(popup),
    ));
    body.capture_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
        let k = e.keystroke.key.as_str();
        match k {
            "escape" => {
                p.choices.remove("calendar");
            }
            "tab" => {
                p.choices.remove("calendar");
                cx.notify();
                return;
            }
            "enter" | "space" => set_day(p, key, &day.to_string(), cx),
            "backspace" | "delete" => set_day(p, key, "", cx),
            _ => {
                if let Some(next) = move_day(day, k) {
                    p.choices.insert("cursor".into(), next.to_string());
                } else {
                    return;
                }
            }
        }
        cx.stop_propagation();
        cx.notify()
    }))
}
#[test]
fn calendar_keys_cross_leap_and_year_boundaries() {
    let day = "2024-02-29".parse().unwrap();
    for (key, to) in [
        ("up", "2024-02-22"),
        ("down", "2024-03-07"),
        ("left", "2024-02-28"),
        ("right", "2024-03-01"),
        ("home", "2024-02-26"),
        ("end", "2024-03-03"),
        ("pageup", "2024-01-29"),
        ("pagedown", "2024-03-29"),
    ] {
        assert_eq!(move_day(day, key).unwrap().to_string(), to);
    }
    assert_eq!(
        move_day("2025-01-31".parse().unwrap(), "pagedown")
            .unwrap()
            .to_string(),
        "2025-02-28"
    );
    assert!(move_day(day, "tab").is_none());
}
