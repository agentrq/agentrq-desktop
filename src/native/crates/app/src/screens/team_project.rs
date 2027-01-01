// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV005 · Project overview, milestones, links, workspace and issue lists.

mod board;
mod pickers;
mod properties;

use board::issues;
pub(super) use board::{load_all, project_issues};
use gpui::{FontWeight, Role, div, rgb};
pub(super) use pickers::{PropertyField, form_choice, relation_options};
use pickers::{filter_choice, issue_choices};
use properties::property_menu;
pub(super) use properties::{ProjectMenu, property_mark, save_property};

use super::{account::*, team_projects::*};
pub(super) fn issue_example() -> Value {
    json!({"assignee":people()[0],"dueDate":"2027-01-18","milestoneId":"m","milestoneName":"First release","id":"i0","identifier":"DES-12","projectId":"design","projectName":"Dashboard","priority":"high","title":"Review navigation","status":"ongoing","description":"Check the **narrow** window.","version":2})
}
pub(super) fn issue_form(p: &mut Page, source: Value, cx: &mut Ctx<Page>) -> View {
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let Some(links) = issue_choices(p, &source, cx) else {
        return p.wait(cx);
    };
    let edit = source["id"].is_string();
    let body = properties(p, &source, Some(links), cx);
    let footer = form_footer(p, cx).child(p.project_action(
        if edit { "Save" } else { "Create issue" },
        cx,
        move |p, cx| {
            if !edit
                && p.value("title", cx).is_empty()
                && let Some(title) = issue_title(&p.value("description", cx))
            {
                p.fields["title"].update(cx, |e, cx| e.set_value(&title, cx));
            }
            if p.required("title", cx).is_none() {
                return;
            }
            let mut fields = patch(p, cx, &source);
            for key in ["projectId", "parentId", "milestoneId"] {
                if let Some(id) = p.choices.get(key) {
                    fields[key] = json!(id);
                } else if let Some(id) = source[key].as_str() {
                    fields[key] = json!(id);
                }
            }
            let team = p.segment(2);
            if edit {
                p.run(
                    request!(
                        r::patch_teams_team_issues_id(&team, s(&source["id"]), &Default::default())
                            .json(&fields)
                    ),
                    Page::saved,
                    cx,
                );
            } else {
                p.run(
                    request!(r::post_teams_team_issues(&team, &Default::default()).json(&fields)),
                    |p, v, cx| {
                        p.refresh();
                        p.message.clear();
                        p.notify(format!("{} created", s(&v["issue"]["identifier"])), cx)
                    },
                    cx,
                );
            }
        },
    ));
    if edit {
        body.child(footer)
    } else {
        large_dialog(p, "New issue", body, footer, cx)
    }
}
pub(super) fn links(p: &mut Page, data: &Value, issue: bool, cx: &mut Ctx<Page>) -> View {
    let mut visible = list(&data["links"])
        .iter()
        .filter(|v| s(&v["removedAt"]).is_empty())
        .collect::<Vec<_>>();
    if p.mode == "link" {
        return link_form(p, &visible, issue, cx);
    }
    visible.sort_by_key(|v| link_group(v));
    let mut b = col()
        .gap(px(8.))
        .child(section_title(p, "Links", visible.len()));
    if visible.is_empty() && issue {
        b = b.child(
            p.help("No links yet: the pull requests, runs and docs its tasks mention show here.")
                .text_size(px(11.8)),
        )
    }
    let mut group = "";
    for link in visible {
        let next = link_group(link);
        if group != next {
            group = next;
            b = b.child(p.help(group))
        }
        let key = s(&link["id"]).to_owned();
        let url = s(&link["url"]).to_owned();
        let doc = doc_id(link).to_owned();
        let label = link["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if doc.is_empty() {
                    s(&link["url"])
                } else {
                    doc.as_str()
                }
            })
            .to_owned();
        let remove_label = format!("Remove {label}");
        b=b.child(div().id(format!("link-{key}")).child(row().flex_nowrap()
            .child(control(p,"open-link",label.clone(),cx,move|p,cx|{
                if !doc.is_empty(){p.go(&format!("/teams/{}/pano/{doc}",p.segment(2)),cx)}
                else if valid_url(&url){cx.open_url(&url)}
            }).h(px(32.)).flex_1().min_w_0().child(ui::icons::icon(r#"<path stroke-width="2" d="M9 15L15 9M10 7L13 4A5 5 0 0 1 20 11L17 14M14 17L11 20A5 5 0 0 1 4 13L7 10"/>"#,14.,p.p.muted))
            .child(line(label,12.,16.,p.p.ink).truncate()))
            .when(link["addedBy"].is_object(),|d|d.child(p.avatar(&link["addedBy"],16.,cx)))
                .child(
                    remove_relation(p, format!("unlink-{key}"),remove_label, cx, move |p, cx| {
                        let team = p.segment(2);
                        let id = p.segment(4);
                        if issue {
                            p.run(
                                request!(r::delete_teams_team_issues_id_links_link(
                                    &team,
                                    s(&p.data["detail"]["issue"]["id"]),
                                    &key,
                                )),
                                Page::saved,
                                cx,
                            )
                        } else {
                            p.run(
                                request!(r::delete_teams_team_projects_id_links_link(
                                    &team, &id, &key
                                )),
                                Page::saved,
                                cx,
                            )
                        }
                    }),
                )));
    }
    b.child(secondary(p, "+ Add a link", "link", cx))
}
// These actions only detach a link or dependency. The linked records stay.
pub(super) fn remove_relation(
    p: &Page,
    id: String,
    title: String,
    cx: &Ctx<Page>,
    act: impl Fn(&mut Page, &mut Ctx<Page>) + 'static,
) -> gpui::Stateful<View> {
    control(p, id, title, cx, act)
        .flex_none()
        .size(px(24.))
        .justify_center()
        .tooltip(ui::tooltip::title("Remove"))
        .child(ui::icons::icon(
            r#"<path stroke-width="2" stroke-linecap="round" d="M6 18L18 6M6 6L18 18"/>"#,
            14.,
            p.p.muted,
        ))
}

fn doc_id(link: &Value) -> &str {
    link["docId"]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| (link["kind"] == "pano").then(|| s(&link["targetId"])))
        .unwrap_or_default()
}
fn link_group(link: &Value) -> &'static str {
    if !doc_id(link).is_empty() {
        "Pano docs"
    } else if link["kind"] == "task" || link["taskId"].is_string() {
        "Tasks"
    } else if link["kind"] == "issue" {
        "Issues"
    } else {
        "Links"
    }
}
fn valid_url(url: &str) -> bool {
    !url.chars().any(char::is_whitespace)
        && url::Url::parse(url)
            .is_ok_and(|u| u.host_str().is_some() && matches!(u.scheme(), "http" | "https"))
}
#[test]
fn project_link_kinds_and_addresses() {
    assert_eq!(
        link_group(&json!({"kind":"pano","targetId":"d"})),
        "Pano docs"
    );
    assert_eq!(link_group(&json!({"docId":"d"})), "Pano docs");
    assert_eq!(link_group(&json!({"taskId":"t"})), "Tasks");
    assert_eq!(link_group(&json!({"kind":"issue"})), "Issues");
    assert_eq!(link_group(&json!({"url":"https://example.org"})), "Links");
    for url in [
        "file:///tmp/a",
        "https://",
        "https://example.org/a b",
        "data:text/plain,abc",
    ] {
        assert!(!valid_url(url))
    }
    assert!(valid_url("https://example.org/path?q=1"));
}
fn link_form(p: &mut Page, visible: &[&Value], issue: bool, cx: &mut Ctx<Page>) -> View {
    let pano = p.choices.get("link-kind").is_none_or(|v| v == "pano");
    let choose = cx.listener(|p, i: &usize, _, cx| {
        p.choices.insert(
            "link-kind".into(),
            if *i == 0 { "pano" } else { "url" }.into(),
        );
        p.error.clear();
        cx.notify();
    });
    let mut form = col().gap(px(12.)).child(ui::forms::segmented(
        "link-kind",
        "Link type",
        vec!["Pano doc".into(), "URL".into()],
        usize::from(!pano),
        ui::forms::SegmentStyle::Default,
        p.p,
        move |i, w, cx| choose(&i, w, cx),
    ));
    if pano {
        let Some(mine) = p.read(
            "my-docs",
            json!({"docs":[{"id":"plan","title":"Release plan"}]}),
            request!(r::get_pano()),
            cx,
        ) else {
            return p.wait(cx);
        };
        let Some(shared) = p.read(
            "team-docs",
            json!({"docs":[]}),
            request!(r::get_teams_team_id_pano(&p.segment(2))),
            cx,
        ) else {
            return p.wait(cx);
        };
        form = form.child(p.field("find-doc", "Search Pano docs", "", cx));
        let q = p.value("find-doc", cx).to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut shown = 0;
        for doc in list(&mine["docs"]).iter().chain(list(&shared["docs"])) {
            let id = s(&doc["id"]);
            let title = doc["title"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or("Untitled");
            if id.is_empty()
                || !seen.insert(id)
                || (!q.is_empty() && !title.to_lowercase().contains(&q))
            {
                continue;
            }
            shown += 1;
            let linked = visible.iter().any(|l| doc_id(l) == id);
            let selected = p.choices.get("document").is_some_and(|v| v == id);
            let owned = list(&mine["docs"]).iter().any(|v| v["id"] == id);
            let already_shared =
                selected && owned && list(&shared["docs"]).iter().any(|v| v["id"] == id);
            let id = id.to_owned();
            form = form.child(p.action(
                ui::forms::Action::Cancel,
                linked,
                &format!(
                    "{}{} · {}",
                    if selected { "✓ " } else { "" },
                    title,
                    if linked {
                        "Already linked"
                    } else if owned {
                        "Yours"
                    } else {
                        doc["ownerName"].as_str().unwrap_or("A teammate")
                    }
                ),
                cx,
                move |p, _, _| {
                    p.choices.insert("document".into(), id.clone());
                },
            ));
            if selected && owned && !already_shared {
                form = form.child(p.help("Adding this document shares it with this team."))
            }
        }
        if shown == 0 {
            form = form.child(p.help("No matching Pano docs."))
        }
    } else {
        form =
            form.child(p.field("url", "URL", "", cx))
                .child(p.field("link_title", "Title", "", cx))
    }
    form.child(row().child(p.choose("Cancel", "", cx)).child(p.form_action(
        "Add",
        if pano {
            !p.choices.contains_key("document")
        } else {
            !valid_url(&p.value("url", cx))
        },
        cx,
        move |p, cx| {
            let body = if pano {
                let Some(doc) = p.choices.get("document") else {
                    p.error = "Choose a Pano doc.".into();
                    return;
                };
                json!({"docId":doc})
            } else {
                let url = p.value("url", cx);
                if !valid_url(&url) {
                    p.error = "Enter an HTTP or HTTPS URL.".into();
                    return;
                }
                json!({"url":url,"title":p.value("link_title",cx)})
            };
            let team = p.segment(2);
            if issue {
                p.run(
                    request!(
                        r::post_teams_team_issues_id_links(
                            &team,
                            s(&p.data["detail"]["issue"]["id"]),
                            &Default::default()
                        )
                        .json(&body)
                    ),
                    Page::saved,
                    cx,
                )
            } else {
                p.run(
                    request!(
                        r::post_teams_team_projects_id_links(
                            &team,
                            &p.segment(4),
                            &Default::default()
                        )
                        .json(&body)
                    ),
                    Page::saved,
                    cx,
                )
            }
        },
    )))
}
fn milestones(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(8.)).child(section_title(
        p,
        "Milestones",
        list(&data["milestones"]).len(),
    ));
    let mut editing = Value::Null;
    for m in list(&data["milestones"]) {
        let key = s(&m["id"]).to_owned();
        let mode = format!("milestone-{key}");
        if mode == p.mode {
            editing = m.clone()
        }
        let url = format!(
            "/teams/{}/projects/{}?tab=issues&milestone={key}",
            p.segment(2),
            p.segment(4)
        );
        let done = m["done"].as_u64().unwrap_or_default();
        let total = m["total"].as_u64().unwrap_or_default();
        let title = s(&m["name"]);
        b=b.child(row().group("milestone-row").h(px(36.)).gap(px(4.)).mr(px(-4.)).flex_nowrap()
          .child(control(p,format!("point-{key}"),format!("Issues of milestone {title}"),cx,move|p,cx|p.go(&url,cx))
             .flex_1().gap(px(12.)).h_full().min_w_0()
             .child(ui::icons::icon(if done>0&&done==total{r#"<path fill="currentColor" stroke-width="1.7" d="M5 21V3H18L15 8L18 13H5"/>"#}else{r#"<path stroke-width="1.7" d="M5 21V3H18L15 8L18 13H5"/>"#},14.,if done>0&&done==total&&p.dark{0xaec477}else{p.p.muted}))
             .child(line(title.to_owned(),13.,18.,p.p.ink).flex_1().min_w_0().truncate().id("point-name").tooltip(ui::tooltip::title(s(&m["description"]).to_owned())))
             .child(p.help(display_day(s(&m["targetDate"]))).id("point-date").tooltip(ui::tooltip::title(target_title(s(&m["targetDate"])))))
             .child(row().flex_none().gap(px(8.)).pl(px(8.)).w(px(if p.compact{112.}else{176.}))
                .child(meter(p,done,total))
                .child(line(format!("{done} / {total}"),11.,16.,p.p.quiet).w(px(44.)).text_right())))
          .child(header_action(p,&format!("Edit milestone {title}"),PENCIL,"milestone-row",cx,move|p,_|p.set_mode(&mode))));
    }
    if !p.mode.starts_with("milestone") {
        return b.child(secondary(p, "+ Add a milestone", "milestone", cx).mt(px(-6.)));
    }
    if p.mode != "milestone" && editing.is_null() {
        return b
            .child(p.help("This milestone was deleted. Your draft is still here."))
            .child(p.field("name", "Name", "", cx))
            .child(p.area("description", "Description", "", cx))
            .child(day_field(p, "targetDate", "Target date", "", cx))
            .child(p.choose("Discard draft", "", cx));
    }
    let delete = editing["id"].as_str().map(|id| {
        let id = id.to_owned();
        let version = editing["version"].as_i64().unwrap_or_default();
        p.action(
            ui::forms::Action::QuietDanger,
            version < 1,
            "Delete",
            cx,
            move |p, _, cx| {
                p.run(
                    request!(
                        r::delete_teams_team_projects_id_milestones_milestone(
                            &p.segment(2),
                            &p.segment(4),
                            &id
                        )
                        .query("version", version)
                    ),
                    Page::saved,
                    cx,
                )
            },
        )
    });
    col()
        .gap(px(12.))
        .child(p.field("name", "Name", s(&editing["name"]), cx))
        .child(p.field("description", "Description", s(&editing["description"]), cx))
        .child(day_field(
            p,
            "targetDate",
            "Target date",
            s(&editing["targetDate"]),
            cx,
        ))
        .child(
            row()
                .children(delete)
                .child(div().flex_1())
                .child(p.choose("Cancel", "", cx))
                .child(p.project_action(
                    if editing["id"].is_string() {
                        "Save"
                    } else {
                        "Add milestone"
                    },
                    cx,
                    move |p, cx| {
                        if p.required("name", cx).is_none() {
                            return;
                        }

                        let (team, id) = (p.segment(2), p.segment(4));
                        let req = if let Some(key) = editing["id"].as_str() {
                            r::patch_teams_team_projects_id_milestones_milestone(
                                &team,
                                &id,
                                key,
                                &Default::default(),
                            )
                        } else {
                            r::post_teams_team_projects_id_milestones(
                                &team,
                                &id,
                                &Default::default(),
                            )
                        };
                        p.run(request!(req.json(&patch(p, cx, &editing))), Page::saved, cx)
                    },
                )),
        )
}
fn archive_patch(archived: bool, version: i64) -> Value {
    json!({"status": if archived {"notstarted"} else {"archived"}, "version":version})
}

fn toggle_archive(p: &mut Page, archived: bool, version: i64, cx: &mut Ctx<Page>) {
    p.run(
        request!(
            r::patch_teams_team_projects_id(&p.segment(2), &p.segment(4), &Default::default())
                .json(&archive_patch(archived, version))
        ),
        Page::saved,
        cx,
    )
}

#[test]
fn archive_instead_uses_the_displayed_version() {
    assert_eq!(
        archive_patch(false, 3),
        json!({"status":"archived","version":3})
    );
    assert_eq!(
        archive_patch(true, 4),
        json!({"status":"notstarted","version":4})
    );
}

fn delete_message(project: &Value) -> String {
    let (_, total, rejected) = totals(project);
    let goes = match total + rejected {
        0 => "Its milestones and links".to_owned(),
        1 => "Its issue, milestones and links".to_owned(),
        n => format!("Its {n} issues, milestones and links"),
    };
    let archive = if project["status"] == "archived" {
        ""
    } else {
        " Archiving keeps it, out of the way."
    };
    format!(
        "Delete {} for the whole team? {goes} go with it.{archive}",
        s(&project["name"])
    )
}
#[test]
fn project_delete_explains_what_goes() {
    let mut v = json!({"name":"Site","counts":{}});
    assert!(delete_message(&v).contains("Its milestones and links go with it. Archiving"));
    v["status"] = json!("archived");
    v["counts"]["rejected"] = json!(1);
    assert!(delete_message(&v).ends_with("Its issue, milestones and links go with it."));
    v["counts"]["rejected"] = json!(2);
    assert!(delete_message(&v).contains("Its 2 issues, milestones and links"));
}
fn progress_summary(done: u64, total: u64, rejected: u64) -> String {
    match (total, rejected) {
        (0, 0) => "No issues yet".into(),
        (_, 0) => format!("{done} of {total} issues completed"),
        _ => format!("{done} of {total} issues completed ({rejected} rejected not counted)"),
    }
}

#[test]
fn progress_explains_the_denominator() {
    assert_eq!(progress_summary(0, 0, 0), "No issues yet");
    assert_eq!(progress_summary(1, 2, 0), "1 of 2 issues completed");
    assert_eq!(
        progress_summary(0, 0, 1),
        "0 of 0 issues completed (1 rejected not counted)"
    );
}

fn progress(p: &Page, project: &Value, cx: &Ctx<Page>) -> View {
    let counts = &project["counts"];
    let (done, total, rejected) = totals(project);
    let summary = progress_summary(done, total, rejected);
    let ratio = done as f32 / total.max(1) as f32;
    let mut out = col()
        .gap(px(8.))
        .child(line("Progress", 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
        .child(
            row()
                .child(
                    line(format!("{:.0}%", ratio * 100.), 24., 30., p.p.ink)
                        .font_weight(FontWeight::BLACK),
                )
                .items_end()
                .child(p.help(summary)),
        )
        .child(
            div()
                .mt(px(2.))
                .w_full()
                .h(px(4.))
                .mb(px(6.))
                .bg(rgb(p.p.line))
                .rounded_full()
                .child(
                    div()
                        .w(gpui::relative(ratio.min(1.)))
                        .h_full()
                        .bg(rgb(if p.dark { 0xaec477 } else { p.p.quiet }))
                        .rounded_full(),
                ),
        )
        .when(!list(&project["working"]["people"]).is_empty(), |d| {
            d.child(
                row()
                    .mt(px(4.))
                    .mb(px(6.))
                    .child(avatars(p, &project["working"], cx))
                    .child(p.help("working on it now")),
            )
        });
    for keys in STATUS[..6].chunks(2) {
        let mut r = row().gap(px(16.)).flex_nowrap();
        for key in keys {
            r = r.child(
                row()
                    .flex_nowrap()
                    .flex_1()
                    .h(px(20.))
                    .child(status_mark(p, key))
                    .child(p.help(label(key)).flex_1())
                    .child(line(
                        counts[key].as_u64().unwrap_or_default().to_string(),
                        12.,
                        16.,
                        p.p.muted,
                    )),
            );
        }
        out = out.child(r)
    }
    out
}
// These are container breakpoints. The sidebar can take 0, 64 or 256px.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Layout {
    Phone,
    #[default]
    Stacked,
    Columns,
}

fn layout(width: gpui::Pixels) -> Layout {
    if width < px(768.) {
        Layout::Phone
    } else if width < px(1024.) {
        Layout::Stacked
    } else {
        Layout::Columns
    }
}

#[test]
fn project_layout_uses_the_space_inside_the_sidebar() {
    assert_eq!(layout(px(767.)), Layout::Phone);
    assert_eq!(layout(px(768.)), Layout::Stacked);
    assert_eq!(layout(px(1023.)), Layout::Stacked);
    assert_eq!(layout(px(1024.)), Layout::Columns);
}

fn project_header(p: &mut Page, project: &Value, issues: bool, cx: &mut Ctx<Page>) -> View {
    let phone = p.small || p.project_layout == Layout::Phone;
    let url = format!("/teams/{}/projects", p.segment(2));
    let base = format!("{}/{}", url, s(&project["id"]));
    let mut tabs = row()
        .when(phone, |d| d.w_full())
        .flex_nowrap()
        .gap_0()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(p.p.line))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }))
        .p(px(4.));
    for (title, active, url) in [
        ("OVERVIEW", !issues, base.clone()),
        ("ISSUES", issues, format!("{base}?tab=issues")),
    ] {
        tabs = tabs.child(
            control(p, title, title, cx, move |p, cx| p.go(&url, cx))
                .when(phone, |d| d.flex_1().justify_center())
                .px(px(18.5))
                .h(px(28.))
                .when(active, |d| {
                    d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(
                    line(title, 10., 15., if active { p.p.accent } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        )
    }
    let archived = project["status"] == "archived";
    let version = project["version"].as_i64().unwrap_or_default();
    let actions = row()
        .flex_nowrap()
        .gap(px(4.))
        .child(
            header_action(
                p,
                "Edit name, description, icon",
                PENCIL,
                "project-head",
                cx,
                |p, _| p.set_mode("edit"),
            )
            .size(px(32.)),
        )
        .child(
            header_action(
                p,
                if archived {
                    "Unarchive project"
                } else {
                    "Archive project"
                },
                r#"<path stroke-width="1.8" d="M3 4H21V8H3ZM5 8V20H19V8M9 12H15"/>"#,
                "project-head",
                cx,
                move |p, cx| toggle_archive(p, archived, version, cx),
            )
            .size(px(32.)),
        )
        .child(
            header_action(p, "Delete project", TRASH, "project-head", cx, |p, _| {
                p.set_mode("delete")
            })
            .size(px(32.)),
        );
    let props=row().gap_x(px(if phone{12.}else{16.})).gap_y(px(4.)).mt(px(8.))
        .child(property_menu(p,project,"status",cx))
        .child(property_menu(p,project,"priority",cx))
        .child(property_menu(p,project,"lead",cx))
        .child(row().flex_nowrap().gap(px(6.)).h(px(28.))
            .child(ui::icons::icon(r#"<path stroke-width="1.75" d="M3 7q0-2 2-2h14q2 0 2 2v11q0 2-2 2H5q-2 0-2-2zM3 10h18M8 3v4m8-4v4"/>"#,14.,p.p.muted))
            .child(project_day(p,"startDate","Start date",project,cx))
            .child(ui::icons::icon(r#"<path stroke-width="2" d="M13.5 4.5 21 12l-7.5 7.5M21 12H3"/>"#,12.,p.p.muted))
            .child(project_day(p,"targetDate","Target date",project,cx)));
    let heading = col()
        .min_w_0()
        .flex_1()
        .child(
            control(p, "all-projects", "Projects", cx, move |p, cx| {
                p.go(&url, cx)
            })
            .self_start()
            .mb(px(4.))
            .child(p.help("Projects")),
        )
        .child(
            row()
                .flex_nowrap()
                .gap(px(10.))
                .child(project_icon(p, project, if phone { 16. } else { 20. }))
                .child(
                    line(
                        s(&project["name"]).to_owned(),
                        if phone { 18. } else { 24. },
                        if phone { 22.5 } else { 30. },
                        p.p.button,
                    )
                    .font_weight(FontWeight::BLACK)
                    .min_w_0()
                    .truncate(),
                ),
        )
        .child(props);
    let mut head = row()
        .items_start()
        .group("project-head")
        .gap(px(16.))
        .flex_nowrap()
        .child(heading)
        .child(actions.flex_none());
    if phone {
        col().gap(px(24.)).child(head).child(tabs)
    } else {
        head = head.child(tabs.flex_none());
        head
    }
}
struct ProjectGroup<'a> {
    name: &'a str,
    owners: Vec<&'a Value>,
    mine: Vec<&'a Value>,
}
fn project_groups<'a>(workspaces: &'a [Value], me: &str) -> Vec<ProjectGroup<'a>> {
    let mut groups = std::collections::BTreeMap::new();
    for w in workspaces {
        let key = ["teamWorkspaceId", "sharedName", "workspaceId"]
            .into_iter()
            .map(|k| s(&w[k]))
            .find(|v| !v.is_empty());
        let Some(key) = key else { continue };
        let group = groups.entry(key).or_insert_with(|| ProjectGroup {
            name: match s(&w["sharedName"]) {
                "" => s(&w["name"]),
                value => value,
            },
            owners: vec![],
            mine: vec![],
        });
        let owner = &w["owner"];
        if owner.is_object() && !group.owners.iter().any(|o| o["userId"] == owner["userId"]) {
            group.owners.push(owner)
        }
        if !me.is_empty() && owner["userId"] == me && !s(&w["workspaceId"]).is_empty() {
            group.mine.push(w)
        }
    }
    let mut groups = groups.into_values().collect::<Vec<_>>();
    groups.sort_by_cached_key(|g| g.name.to_lowercase());
    groups
}
#[test]
fn team_project_groups_fold_forks_and_only_offer_my_removal() {
    let rows = json!([{"workspaceId":"1","name":"fork","teamWorkspaceId":"t","sharedName":"Lab","owner":{"userId":"mine"}},{"workspaceId":"2","name":"Lab","teamWorkspaceId":"t","owner":{"userId":"mine"}},{"workspaceId":"3","name":"Lab","teamWorkspaceId":"t","owner":{"userId":"other"}},{"workspaceId":"4","name":"Archive"},{"name":"incomplete"}]);
    let groups = project_groups(list(&rows), "mine");
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].name, "Archive");
    assert!(groups[0].mine.is_empty());
    assert_eq!(groups[1].name, "Lab");
    assert_eq!(groups[1].owners.len(), 2);
    assert_eq!(groups[1].mine.len(), 2);
    assert!(project_groups(list(&rows), "")[1].mine.is_empty());
}
fn project_workspaces(p: &Page, rows: &[Value], cx: &Ctx<Page>) -> View {
    let groups = project_groups(rows, my_member(&p.data));
    let mut section = col().child(section_title(p, "Working on it", groups.len()).mb(px(10.)));
    for (index, g) in groups.into_iter().enumerate() {
        let mut item = row()
            .id(("project-space", index))
            .h(px(32.))
            .flex_nowrap()
            .gap(px(10.))
            .group("project-space")
            .child(ui::icons::icon(ui::icons::WORKSPACE_ICON, 14., p.p.muted))
            .child(
                line(g.name.to_owned(), 13., 18., p.p.ink)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            );
        for w in g.mine {
            let id = s(&w["workspaceId"]).to_owned();
            item = item.child(header_action(
                p,
                &format!("Take {} off the project", s(&w["name"])),
                r#"<path stroke-width="2.5" d="M6 18L18 6M6 6L18 18"/>"#,
                "project-space",
                cx,
                move |p, cx| {
                    p.run(
                        request!(r::delete_teams_team_projects_id_workspaces_workspace(
                            &p.segment(2),
                            &p.segment(4),
                            &id
                        )),
                        Page::saved,
                        cx,
                    )
                },
            ));
        }
        let mut owners = row().gap_0();
        for (n, owner) in g.owners.into_iter().enumerate() {
            owners = owners.child(
                div()
                    .id(("owner", n))
                    .ml(px(-4.))
                    .child(p.avatar(owner, 16., cx)),
            );
        }
        section = section.child(item.child(owners));
    }
    section
}

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (team, id) = (p.segment(2), p.segment(4));
    let data = match detail(
        p,
        "project",
        json!({"project":example(),"milestones":[{"id":"m","name":"First release","targetDate":"2027-01-20"}]}),
        request!(r::get_teams_team_projects_id(&team, &id)),
        cx,
    ) {
        Ok(data) => data,
        Err(view) => return view,
    };
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let project = &data["project"];
    let version = project["version"].as_i64().unwrap_or_default();
    let tab = p.query("tab") == "issues";
    let phone = p.small || p.project_layout == Layout::Phone;
    let header = project_header(p, project, tab, cx).pb(px(if tab || phone { 0. } else { 12. }));

    let mut b = col().gap(px(16.));
    if p.mode == "delete" {
        use ui::confirmation::{Confirmation, Variant};
        use ui::forms::Action;
        let prompt = Confirmation::new(Variant::Danger, "Delete project", p.p, p.tight);
        let footer = prompt
            .footer()
            .child(p.choose("Cancel", "", cx))
            .when(project["status"] != "archived", |d| {
                d.child(p.action(
                    Action::Cancel,
                    false,
                    "Archive instead",
                    cx,
                    move |p, _, cx| {
                        p.set_mode("");
                        toggle_archive(p, false, version, cx)
                    },
                ))
            })
            .child(
                Action::Danger
                    .render(
                        "submit-form",
                        "Delete project",
                        p.p,
                        p.busy,
                        cx.listener(move |p, _, _, cx| {
                            cx.stop_propagation();
                            if p.mode == "delete" && !p.busy {
                                p.run(
                                    request!(
                                        r::delete_teams_team_projects_id(
                                            &p.segment(2),
                                            &p.segment(4)
                                        )
                                        .query("version", version)
                                    ),
                                    |p, _, cx| {
                                        p.go(&format!("/teams/{}/projects", p.segment(2)), cx)
                                    },
                                    cx,
                                );
                                cx.notify()
                            }
                        }),
                    )
                    .debug_selector(|| "confirmation-submit".into()),
            );
        p.question.set(Some((
            "Delete project",
            prompt.render(
                delete_message(project),
                footer,
                cx.listener(|p, _, _, cx| super::account_delete::dismiss(p, cx)),
            ),
        )));
    }
    if p.mode == "link" {
        let body = links(p, &data, false, cx);
        return dialog(p, "Add a link", body, cx);
    }
    if p.mode.starts_with("milestone") {
        let body = milestones(p, &data, cx);
        return dialog(
            p,
            if p.mode == "milestone" {
                "New milestone"
            } else {
                "Edit milestone"
            },
            body,
            cx,
        );
    }
    if p.mode == "edit" {
        if !roster(p, cx) {
            return p.wait(cx);
        }
        let edit_version = p
            .choices
            .entry("edit-version".into())
            .or_insert_with(|| version.to_string())
            .parse::<i64>()
            .unwrap_or(version);
        b = b.child(properties(p, project, None, cx));
        let footer = form_footer(p, cx).child(p.project_action("Save", cx, move |p, cx| {
            if p.required("name", cx).is_none() {
                return;
            }
            let mut fields = patch(p, cx, &p.data["detail"]["project"]);
            fields["version"] = json!(edit_version);
            p.run(
                request!(
                    r::patch_teams_team_projects_id(&team, &id, &Default::default()).json(&fields)
                ),
                Page::saved,
                cx,
            )
        }));
        return large_dialog(p, "Edit project", b, footer, cx);
    } else if p.mode == "issue" {
        let form = issue_form(p, json!({"projectId":id}), cx);
        if p.team_dialog.get().is_none() {
            return dialog(p, "New issue", form, cx);
        }
        return form;
    } else if tab {
        b = issues(p, &data, cx).when(phone, |d| d.mt(px(-10.)));
    } else {
        let left = col()
            .gap(px(10.))
            .min_w_0()
            .when(!s(&project["summary"]).is_empty(), |d| {
                d.child(line(
                    s(&project["summary"]).to_owned(),
                    15.,
                    24.,
                    p.p.button,
                ))
            })
            .when(!s(&project["description"]).is_empty(), |d| {
                d.child(document(p, &project["description"], cx))
            })
            .when(
                s(&project["summary"]).is_empty() && s(&project["description"]).is_empty(),
                |d| d.child(secondary(p, "+ Add a summary and description", "edit", cx)),
            )
            .child(milestones(p, &data, cx).mt(px(22.)));
        b = b
            .child(progress(p, project, cx))
            .child(project_workspaces(p, list(&data["workspaces"]), cx).mt(px(18.)));
        if p.mode == "workspace" {
            let Some(spaces) = shared_choices(p, &data, false, cx) else {
                return p.wait(cx);
            };
            b = col().gap(px(12.));
            if spaces.is_empty() {
                b=b.child(p.help("Only workspaces shared with the team with their tasks visible can join this project.")).child(p.link("Share a workspace with the team",format!("/teams/{team}/settings?tab=workspaces"),cx));
            } else {
                b = b.child(
                    p.help("Its agent's work on this project shows here for the whole team."),
                );
            }
            for w in spaces {
                let wid = s(&w["id"]).to_owned();
                let name = s(&w["name"]);
                let shared = s(&w["sharedName"]);
                b = b.child(
                    control(p, format!("candidate-{wid}"), name, cx, move |p, cx| {
                        p.run(
                            request!(
                                r::post_teams_team_projects_id_workspaces(
                                    &p.segment(2),
                                    &p.segment(4),
                                    &Default::default()
                                )
                                .json(&json!({"workspaceId":wid}))
                            ),
                            Page::saved,
                            cx,
                        )
                    })
                    .w_full()
                    .h(px(36.))
                    .px(px(8.))
                    .child(ui::icons::icon(ui::icons::WORKSPACE_ICON, 14., p.p.muted))
                    .child(line(name.to_owned(), 13., 18., p.p.ink).flex_1().truncate())
                    .when(!shared.is_empty() && shared != name, |d| {
                        d.child(p.help(format!("in {shared}")))
                    }),
                )
            }
            b = b.child(p.choose("Close", "", cx));
            return dialog(p, "Add my workspace", b, cx);
        } else {
            b = b.child(secondary(p, "+ Add my workspace", "workspace", cx).mt(px(-16.)))
        }
        b = b.child(links(p, &data, false, cx).mt(px(16.)));
        let stacked = p.project_layout != Layout::Columns;
        b = col().gap(px(36.)).child(
            div()
                .flex()
                .items_start()
                .gap(px(40.))
                .when(stacked, |d| d.flex_col())
                .child(
                    left.when(!stacked, |d| d.flex_1())
                        .when(stacked, |d| d.w_full()),
                )
                .child(
                    b.when(!stacked, |d| d.w(px(320.)))
                        .when(stacked, |d| d.w_full()),
                ),
        );
    }
    project_page(p, header, b, cx)
}

pub(super) fn project_page(p: &Page, header: View, b: View, cx: &Ctx<Page>) -> View {
    let page = cx.weak_entity();
    p.with_header(header, b)
        .on_children_prepainted(move |children, _, cx| {
            if let Some(scroll) = children.first() {
                let next = layout(scroll.size.width);
                let _ = page.update(cx, |p, cx| {
                    if p.project_layout != next {
                        p.project_layout = next;
                        cx.notify();
                    }
                });
            }
        })
}

fn candidates(spaces: &Value, project: &Value, me: &str, work: bool) -> Vec<Value> {
    if me.is_empty() {
        return vec![];
    }
    let mapped = list(&project["workspaces"]);
    let mut result = vec![];
    if work {
        for ws in mapped
            .iter()
            .filter(|w| w["owner"]["userId"] == me && w["workspaceId"].is_string())
        {
            result.push(json!({"id":ws["workspaceId"],"name":ws["name"]}));
        }
    }
    result.extend(
        list(&spaces["workspaces"])
            .iter()
            .filter(|ws| {
                ws["owner"]["userId"] == me
                    && ws["tasks"] == true
                    && ws["id"].is_string()
                    && s(&ws["forkOfId"]).is_empty()
                    && !mapped.iter().any(|w| w["workspaceId"] == ws["id"])
            })
            .cloned(),
    );
    result
}
pub(super) fn shared_choices(
    p: &mut Page,
    project: &Value,
    work: bool,
    cx: &mut Ctx<Page>,
) -> Option<Vec<Value>> {
    if !roster(p, cx) {
        return None;
    }
    let spaces=p.read("shares",json!({"workspaces":[{"name":"Studio","id":"studio","owner":{"userId":"u0"},"tasks":true}]}),request!(r::get_teams_team_id_workspaces(&p.segment(2))),cx)?;
    Some(candidates(&spaces, project, my_member(&p.data), work))
}
#[test]
fn workspaces_offer_only_my_shared_roots_with_task_access() {
    let spaces = json!({"workspaces":[{"id":"a","tasks":true,"owner":{"userId":"kai"}},{"id":"b","tasks":false,"owner":{"userId":"kai"}},{"id":"c","tasks":true,"owner":{"userId":"kai"},"forkOfId":"a"},{"id":"d","tasks":true,"owner":{"userId":"other"}},{"id":"e","tasks":true,"owner":{"userId":"kai"}}]});
    let project = json!({"workspaces":[{"workspaceId":"e","owner":{"userId":"kai"}}]});
    assert_eq!(
        candidates(&spaces, &project, "kai", false),
        vec![spaces["workspaces"][0].clone()]
    );
    let choices = candidates(&spaces, &project, "kai", true);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0]["id"], "e");
}
