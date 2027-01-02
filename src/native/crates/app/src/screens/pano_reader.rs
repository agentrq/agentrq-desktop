// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Read-only note content, task links, sharing and comments.
use super::*;

use std::rc::Rc;
// Documents cannot submit chat actions. Keep unsupported components as source,
// while resolving media only against the document files.
fn note_surface(source: &str) -> Option<content::card::Surface> {
    let messages: Vec<serde_json::Value> = serde_json::from_str(source).ok()?;
    if messages.iter().any(|m| m["version"] != "1.0") {
        return None;
    }
    let mut surface = crate::records::surface(&json!({"type":"a2ui","messages":messages}))?;
    for node in &surface.components {
        if !matches!(
            node["component"].as_str()?,
            "Text"
                | "Row"
                | "Column"
                | "Card"
                | "Tabs"
                | "Divider"
                | "Icon"
                | "Chart"
                | "Image"
                | "Video"
                | "AudioPlayer"
                | "List"
        ) {
            return None;
        }
    }
    surface.status = content::card::Status::ReadOnly;
    Some(surface)
}

fn markdown(
    source: &str,
    color: Paper,
    p: Palette,
    doc: Option<&Rc<Doc>>,
    section: usize,
    window: &mut Window,
    cx: &mut Cx,
) -> Div {
    markdown_files(&[], source, color, p, doc, section, window, cx)
}
pub(super) fn markdown_files(
    uploads: &[r::PanoUpload],
    source: &str,
    color: Paper,
    p: Palette,
    doc: Option<&Rc<Doc>>,
    section: usize,
    window: &mut Window,
    cx: &mut Cx,
) -> Div {
    let host = cx.weak_entity();
    let mut md = std::borrow::Cow::Borrowed(source);
    let files = doc.and_then(|d| d.files.as_deref()).unwrap_or_default();
    use crate::shell::inline_image::{self, Source};
    let mut pictures: Vec<_> = uploads
        .iter()
        .filter_map(|u| Some((u.filename.clone()?, None, Source::Draft(u.data.clone()?))))
        .collect();
    for f in files {
        let name = f.filename.as_deref().unwrap_or_default();
        if let (Some(id), Some(fid)) = (doc.and_then(|d| d.id.clone()), f.id.clone()) {
            pictures.push((name.to_owned(), f.url.clone(), Source::Note(id, fid)));
        }
        if !name.is_empty() && md.contains(name) {
            md = md
                .replace(&format!("]({name})"), &format!("](attachment:{name})"))
                .into();
        }
    }
    let note = doc.cloned();
    let send: content::SendAction = Rc::new(move |event, w, cx| {
        if let content::Action::AttachmentPreview { language, source } = event {
            let _ = host.update(cx, |t, cx| t.expand_note_diagram(language, source, cx));
        } else if let content::Action::Link(url) | content::Action::Media(url) = event {
            if let Some(name) = url.strip_prefix("attachment:")
                && let Some(d) = &note
                && let Some(file) = d
                    .files
                    .iter()
                    .flatten()
                    .find(|f| f.filename.as_deref() == Some(name))
            {
                let _ = host.update(cx, |t, cx| {
                    t.open_note_file((**d).clone(), file.clone(), false, cx)
                });
            } else if !url.starts_with("attachment:") {
                let _ = host.update(cx, |t, cx| t.message_link(url, w, cx));
            }
        }
    });
    // Each checklist boundary starts a new Markdown document. Preserve its selection,
    // diagram mode and zoom across redraws without sharing them with adjacent blocks.
    let id = doc.and_then(|d| d.id.as_deref()).unwrap_or("comment");
    let palette = color.markdown_palette(p);
    let state = window.use_keyed_state(format!("pano-markdown-{id}-{section}"), cx, |_, cx| {
        (
            content::Document::default(),
            content::View::new(palette, send.clone(), cx),
        )
    });
    let (document, v) = state.update(cx, |(document, v), _| {
        *document = document.update_pano(&md);
        v.pano = doc.is_some();
        v.markdown_size = doc.is_none().then_some(13.);
        v.palette = palette;
        v.send = send;
        (document.clone(), v.clone())
    });
    let mut v = v;
    inline_image::install_card(&mut v, cx, pictures.clone());
    inline_image::install(&mut v, cx, pictures);
    document.view_with_code(&v, |lang, code| {
        if lang != "a2ui" {
            return None;
        }
        Some(note_surface(code)?.compile().view(&v, window, cx))
    })
}

#[test]
fn pano_cards_are_read_only_and_unsupported_blocks_keep_their_source() {
    let source = r#"[{"version":"1.0","createSurface":{"surfaceId":"m","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"}},{"version":"1.0","updateComponents":{"surfaceId":"m","components":[{"id":"root","component":"Text","text":"Ready"}]}}]"#;
    let card = note_surface(source).unwrap();
    assert_eq!(card.status, content::card::Status::ReadOnly);
    assert_eq!(card.components[0]["text"], "Ready");
    for good in ["Image", "Video", "AudioPlayer", "List"] {
        assert!(note_surface(&source.replace("Text", good)).is_some());
    }
    for bad in ["Button", "TextField", "Unknown"] {
        assert!(note_surface(&source.replace("Text", bad)).is_none());
    }
    assert!(note_surface(&source.replace("1.0", "0.9")).is_none());
    assert!(note_surface(&source.replace("root", "missing")).is_none());
    assert!(note_surface("[]").is_none());
    assert!(note_surface("invalid").is_none());
}

// The reader's side column, title and paper use independent container widths.
fn paper_metrics(width: f32) -> (f32, f32, f32) {
    let inset = if width >= 640. { 40. } else { 24. };
    let size = if width >= 768. { 30. } else { 24. };
    (inset, size, size * 1.25)
}

#[test]
fn reader_typography_does_not_depend_on_a_side_column() {
    assert_eq!(paper_metrics(639.), (24., 24., 30.));
    assert_eq!(paper_metrics(640.), (40., 24., 30.));
    assert_eq!(paper_metrics(767.), (40., 24., 30.));
    assert_eq!(paper_metrics(768.), (40., 30., 37.5));
    assert_eq!(paper_metrics(1006.), (40., 30., 37.5));
}

impl Desktop {
    pub(in super::super) fn note_reader(
        &mut self,
        d: Doc,
        team: bool,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let d = Rc::new(d);
        let color = paper(d.color.as_deref().unwrap_or_default());
        let id = d.id.clone().unwrap_or_default();
        let available = width(self, w);
        let enlarged = available >= 1024.
            && if team {
                self.article().enlarged
            } else {
                self.pages.notes.enlarged
            };
        let wide = available >= 1024. && !enlarged;
        let (inset, size, line) = paper_metrics(available);
        let clock = AccountClock::current(cx);
        let updated = d
            .updated_at
            .as_deref()
            .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
            .map(|v| {
                v.with_timezone(&chrono::Local)
                    .format(clock.stamp_format())
                    .to_string()
            })
            .unwrap_or_else(|| {
                if self.demo {
                    "Oct 14, 11:00 AM".into()
                } else {
                    stamp(&d)
                }
            });
        let author = owner(&self.board, &d);
        let mut sheet = sheet(color, self.dark)
            .px(px(inset))
            .pt(px(40.))
            .pb(px(32.))
            .mt(px(12.))
            .gap(px(4.))
            .child(
                text(d.title.clone().unwrap_or_default(), size, line, color.ink)
                    .font_weight(FontWeight::BLACK),
            )
            .child(if team {
                row()
                    .gap(px(6.))
                    .child(ui::rows::avatar(
                        &author,
                        p,
                        24.,
                        d.additional
                            .get("ownerPicture")
                            .and_then(|v| v.as_str())
                            .and_then(|url| self.connection.picture(&self.profile, url)),
                    ))
                    .child(text(author, 11., 16., color.ink).font_weight(FontWeight::BOLD))
                    .child(text(format!("· updated {updated}"), 11., 16., color.ink))
            } else {
                let creator = d
                    .created_by_workspace_id
                    .as_deref()
                    .and_then(|id| self.board.space(id))
                    .map_or("You", |s| s.name.as_str());
                text(
                    format!("By {creator} · updated {updated} by {author}"),
                    11.,
                    16.,
                    color.ink,
                )
            })
            .when(d.checklist_total.unwrap_or_default() > 0, |dive| {
                dive.child(progress(&d, color).max_w(px(384.)).mt(px(12.)))
            })
            .child(
                div()
                    .border_t_1()
                    .border_color(rgba(0x00000019))
                    .my(px(16.)),
            );
        let source = d.markdown.as_deref().unwrap_or_default();
        let checks = items(source);
        let lines = source.lines().collect::<Vec<_>>();
        let mut start = 0;
        for item in checks {
            if item.line > start {
                sheet = sheet.child(
                    markdown(
                        &lines[start..item.line].join("\n"),
                        color,
                        p,
                        Some(&d),
                        start,
                        w,
                        cx,
                    )
                    .mb(px(4.)),
                )
            }
            start = item.line + 1;
            // 0.55em margin plus the space after the checkbox in Markdown.
            let check_gap = px(11.);
            if team {
                sheet = sheet.child(
                    row()
                        .items_start()
                        .gap(check_gap)
                        .child(check_mark(item.done, color, 14.))
                        .child(fill().child(markdown(
                            &item.title,
                            color,
                            p,
                            Some(&d),
                            item.line,
                            w,
                            cx,
                        ))),
                );
                continue;
            }
            let doc = d.clone();
            let i = item.clone();
            let assign = item.clone();
            let other = d.clone();
            let mark = check_mark(item.done, color, 14.);
            let mut check = row()
                .group("item")
                .gap(check_gap)
                .items_start()
                .child(if item.follows {
                    held_mark(("check", item.line), mark).into_any_element()
                } else {
                    button(
                        ("check", item.line),
                        "Toggle item",
                        p,
                        cx,
                        move |t, _, cx| t.edit_item((*doc).clone(), i.clone(), None, false, cx),
                    )
                    .child(mark)
                    .into_any_element()
                })
                .child(fill().child(markdown(&item.title, color, p, Some(&d), item.line, w, cx)));
            let mut assignment = None;
            if item.assigned
                && let Some((_, tail)) = lines[item.line].rsplit_once(" → [@")
                && let Some((name, link)) = tail.split_once("](")
            {
                let path = link.split([' ', ')']).next().unwrap_or_default().to_owned();
                if path.starts_with("/workspaces/") {
                    let status = assignment_status(lines[item.line]).unwrap_or_default();
                    let status = if status == "done" {
                        "Completed"
                    } else {
                        crate::model::label(status)
                    };
                    let task = path.rsplit('/').next().unwrap_or_default();
                    assignment = Some((path.clone(), format!("@{name} · {status} · {task}")));
                    check = check.child(
                        chip(
                            ("assignee", item.line),
                            format!("@{name}"),
                            p,
                            cx,
                            move |t, _, _| t.visit(path.clone()),
                        )
                        .bg(rgb(color.swatch)),
                    );
                }
            }
            sheet = sheet.child(
                check.child(
                    button(
                        ("assign", item.line),
                        if assignment.is_some() {
                            "Reassign to"
                        } else {
                            "Assign to workspace"
                        },
                        p,
                        cx,
                        move |t, w, cx| {
                            let spaces = t.board.spaces.clone();
                            let mut actions = Vec::new();
                            let title = if let Some((_, label)) = &assignment {
                                actions.push(label.clone());
                                actions.push(
                                    if assign.manual {
                                        "Tick when its task completes"
                                    } else {
                                        "Tick by hand"
                                    }
                                    .into(),
                                );
                                "Assigned"
                            } else {
                                "Assign to workspace"
                            };
                            let offset = actions.len();
                            actions.extend(spaces.iter().map(|s| {
                                if offset == 0 {
                                    s.name.clone()
                                } else {
                                    format!("Reassign to {}", s.name)
                                }
                            }));
                            if actions.is_empty() {
                                t.toast = Some("No workspaces yet.".into());
                                return;
                            }
                            let d = other.clone();
                            let i = assign.clone();
                            let current = assignment.clone();
                            t.choose(title, actions, None, p, w, cx, move |t, j, _, cx| {
                                if j >= offset {
                                    t.edit_item(
                                        (*d).clone(),
                                        i.clone(),
                                        Some(spaces[j - offset].clone()),
                                        false,
                                        cx,
                                    )
                                } else if j == 1 {
                                    t.edit_item((*d).clone(), i.clone(), None, true, cx)
                                } else if let Some((path, _)) = &current {
                                    t.visit(path.clone())
                                }
                            })
                        },
                    )
                    .opacity(0.)
                    .group_hover("item", |style| style.opacity(1.))
                    .focus_visible(|s| s.opacity(1.))
                    .child(text("@", 14., 22., color.ink)),
                ),
            )
        }
        if start < lines.len() {
            sheet = sheet.child(
                markdown(&lines[start..].join("\n"), color, p, Some(&d), start, w, cx)
                    .when(start > 0, |d| d.mt(px(6.5)).mb(px(10.5))),
            )
        }
        let mut side = column()
            .gap(px(8.))
            .min_w_0()
            .when(wide, |s| s.w(px(320.)))
            .when(!wide, |s| s.w_full())
            .child(
                row().child(text("Id", 12., 16., p.muted).w(px(58.))).child(
                    ui::copy::button("copy-id", "Copy note ID", id.clone(), p)
                        .caption(id.clone())
                        .font_family(ui::fonts::system_mono())
                        .icon_size(0.)
                        .gap_0()
                        .text_size(px(12.))
                        .text_color(rgb(p.button)),
                ),
            )
            .child(
                row()
                    .child(text("Expires", 12., 16., p.muted).w(px(58.)))
                    .child(text(expiry(&d), 12., 16., p.button)),
            )
            .when(!team, |s| {
                s.child(
                    row()
                        .child(text("Paper", 12., 16., p.muted).w(px(58.)))
                        .child(text(color.label, 12., 16., p.button)),
                )
            });
        if !team {
            side = self.sharing(side, &id, p, cx);
        }
        let mut metadata = None;
        if enlarged && !team {
            metadata = Some(side.flex_1());
            side = column().gap(px(8.)).min_w_0();
        }
        for (label, files) in [("Linked files", &d.files), ("Attachments", &d.attachments)] {
            if !team && label == "Attachments" {
                side = side.child(
                    row()
                        .mt(px(16.))
                        .child(caps(label, p.muted).font_weight(FontWeight::BOLD))
                        .child(fill())
                        .child(
                            button("attach", "Attach files", p, cx, |t, _, cx| {
                                t.note_files(false, cx)
                            })
                            .child(caps("+ Attach", p.quiet).font_weight(FontWeight::BLACK)),
                        ),
                );
                if files.as_ref().is_none_or(Vec::is_empty) {
                    side = side.child(text("No attachments.", 11., 16., p.muted));
                }
            }
            if let Some(files) = files.as_ref().filter(|v| !v.is_empty()) {
                if team || label == "Linked files" {
                    side = side.child(
                        caps(label, p.muted)
                            .mt(px(16.))
                            .font_weight(FontWeight::BOLD),
                    );
                }
                for f in files {
                    let file = f.clone();
                    let copy = f.clone();
                    let doc = d.clone();
                    let note = d.clone();
                    let id = format!("{label}{}", f.id.as_deref().unwrap_or_default());
                    let name = f.filename.clone().unwrap_or_default();
                    side = side.child(
                        row()
                            .group("file")
                            .gap(px(6.))
                            .child(
                                button(id.clone(), name.clone(), p, cx, move |t, _, cx| {
                                    t.open_note_file((*doc).clone(), file.clone(), false, cx)
                                })
                                .min_w_0()
                                .child(
                                    text(name, 12., 18., p.button)
                                        .font_family(ui::fonts::system_mono())
                                        .underline()
                                        .truncate(),
                                ),
                            )
                            .child(text(
                                format!("{} B", f.size.unwrap_or_default()),
                                10.,
                                15.,
                                p.quiet,
                            ))
                            .child(
                                button(
                                    format!("download-{id}"),
                                    "Download file",
                                    p,
                                    cx,
                                    move |t, _, cx| {
                                        t.open_note_file((*note).clone(), copy.clone(), true, cx)
                                    },
                                )
                                .opacity(0.)
                                .group_hover("file", |s| s.opacity(1.))
                                .focus_visible(|s| s.opacity(1.))
                                .child(icon(
                                    ui::icons::EXPORT,
                                    14.,
                                    p.quiet,
                                )),
                            ),
                    )
                }
            }
        }
        if !team {
            let discussion = self.personal_side(d, p, w, cx);
            side = if let Some(info) = metadata {
                row()
                    .items_start()
                    .gap(px(24.))
                    .child(info)
                    .child(side.flex_1())
                    .child(discussion.min_w_0().flex_1())
            } else {
                side.child(discussion)
            }
        }
        if wide {
            row().items_start().gap(px(32.)).child(sheet).child(side)
        } else {
            column()
                .gap(px(32.))
                .child(sheet.flex_none().w_full())
                .child(side)
        }
    }
    fn sharing(&mut self, mut side: Div, id: &str, p: Palette, cx: &mut Cx) -> Div {
        let a = self.article();
        if let Some(error) = &a.share_error {
            side = side.child(chip(
                "retry-share",
                format!("{error}   Retry"),
                p,
                cx,
                |t, _, _| t.article().revision = None,
            ))
        }
        if !a.teams.is_empty() {
            side = side
                .child(
                    caps("Share with a team", p.muted)
                        .mt(px(16.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(text(
                    "Its members read it on the team's Pano, without editing it.",
                    11.,
                    16.,
                    p.muted,
                ))
        }
        for team in &a.teams {
            let team = team.clone();
            let remove = a.shares.iter().any(|s| s.team_id == team.id);
            let note = id.to_owned();
            let title = team.name.clone().unwrap_or_default();
            let unshare = format!(
                "Teammates in {title} will stop seeing {} immediately.",
                a.doc
                    .as_ref()
                    .and_then(|d| d.title.as_deref())
                    .unwrap_or("this note")
            );
            side = side.child(
                button(
                    format!("team-{}", team.id.as_deref().unwrap_or_default()),
                    format!(
                        "{} {title}",
                        if remove {
                            "Stop sharing with"
                        } else {
                            "Share with"
                        }
                    ),
                    p,
                    cx,
                    move |t, w, cx| {
                        let team = team.clone();
                        let note = note.clone();
                        if remove {
                            t.ask(
                                "Stop sharing",
                                unshare.clone(),
                                "Stop sharing",
                                p,
                                w,
                                cx,
                                move |t, cx| t.switch_share(note.clone(), team.clone(), true, cx),
                            )
                        } else {
                            t.switch_share(note, team, false, cx)
                        }
                    },
                )
                .role(gpui::Role::Switch)
                .aria_toggled(if remove {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .h(px(40.))
                .mt(px(-6.))
                .child(
                    text(
                        title,
                        12.,
                        18.,
                        if p.stage == ui::theme::DARK.stage {
                            0xd4d4d8
                        } else {
                            0x364153
                        },
                    )
                    .font_weight(FontWeight::BOLD),
                )
                .child(fill())
                .child(ui::forms::switch_track(remove, p)),
            )
        }
        side
    }
    // Asked once; one that cannot be read keeps its id.
    fn read_title(&mut self, key: Key, cx: &mut Cx) {
        self.pages.titles.insert(key.clone(), None);
        let target = key.clone();
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                r::get_workspaces_id_tasks_task_id(&target.space, &target.id)
                    .send(&api)
                    .await
            },
            move |t, result, _| {
                let title = result.ok().and_then(|v| v.task).and_then(|v| v.title);
                t.pages.titles.insert(key, title);
            },
        )
    }
    fn personal_side(&mut self, d: Rc<Doc>, p: Palette, w: &mut Window, cx: &mut Cx) -> Div {
        let id = d.id.clone().unwrap_or_default();
        let mut side = column().gap(px(10.));
        if let Some(tasks) = d.tasks.as_ref().filter(|v| !v.is_empty()) {
            side = side.child(
                caps("Related tasks", p.muted)
                    .mt(px(16.))
                    .font_weight(FontWeight::BOLD),
            );
            for task in tasks {
                let ws = task.workspace_id.clone().unwrap_or_default();
                let key = Key {
                    space: ws.clone(),
                    id: task.task_id.clone().unwrap_or_default(),
                };
                let path = key.path(&format!("/pano/{id}/chat"));
                let name = self
                    .board
                    .space(&ws)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| ws.clone());
                if self.board.task(&key).is_none() && !self.pages.titles.contains_key(&key) {
                    self.read_title(key.clone(), cx);
                }
                let found = self.board.task(&key);
                let title = found.map_or_else(
                    || {
                        let read = self.pages.titles.get(&key).cloned().flatten();
                        read.unwrap_or_else(|| key.id.clone())
                    },
                    |task| task.title.clone(),
                );
                let status = related_status(task.status.as_deref().unwrap_or_default());
                let tooltip = title.clone();
                let tone = found.map_or_else(
                    || {
                        Task {
                            status: task.status.clone().unwrap_or_default(),
                            ..Default::default()
                        }
                        .tone()
                    },
                    Task::tone,
                );
                side = side.child(
                    row()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(format!("status-{}-{}", ws, key.id))
                                .role(Role::Image)
                                .aria_label(status)
                                .tooltip(ui::tooltip::title(status))
                                .child(ui::icons::mark(tone, p, 0, true)),
                        )
                        .child(
                            button(
                                format!("task-{}-{}", ws, key.id),
                                title.clone(),
                                p,
                                cx,
                                move |t, _, _| t.visit(path.clone()),
                            )
                            .min_w_0()
                            .tooltip(ui::tooltip::title(tooltip.clone()))
                            .child(
                                text(title, 12., 16., p.button)
                                    .font_weight(FontWeight::BOLD)
                                    .underline()
                                    .truncate(),
                            ),
                        )
                        .child(
                            button(
                                format!("ws-{}", key.id),
                                name.clone(),
                                p,
                                cx,
                                move |t, _, _| t.visit(format!("/workspaces/{ws}")),
                            )
                            .child(text(name, 11., 16., p.muted).truncate()),
                        ),
                );
            }
        }
        side = side.child(
            caps("Comments", p.muted)
                .mt(px(14.))
                .font_weight(FontWeight::BOLD),
        );
        let comments = d.comments.as_deref().unwrap_or_default();
        if comments.is_empty() {
            side = side.child(text("No comments yet.", 12., 16., p.quiet))
        }
        let clock = AccountClock::current(cx);
        for (index, c) in comments.iter().enumerate() {
            let name = c
                .workspace_id
                .as_deref()
                .and_then(|v| self.board.space(v))
                .map_or("You", |s| &s.name);
            let date = c
                .created_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|t| {
                    format!(
                        " · {}",
                        t.with_timezone(&chrono::Local).format(clock.stamp_format())
                    )
                })
                .unwrap_or_default();
            side = side.child(
                column()
                    .pl(px(12.))
                    .border_l_2()
                    .border_color(rgb(p.line))
                    .child(
                        row()
                            .child(
                                text(name.to_string(), 10., 15., p.button)
                                    .font_weight(FontWeight::BOLD),
                            )
                            .child(text(date, 10., 15., p.quiet)),
                    )
                    .child(
                        markdown(
                            c.body.as_deref().unwrap_or_default(),
                            Paper {
                                bg: p.stage,
                                body: p.button,
                                ..PAPERS[0]
                            },
                            p,
                            None,
                            index,
                            w,
                            cx,
                        )
                        .text_size(px(13.))
                        .line_height(px(21.)),
                    ),
            )
        }
        let input = self
            .pages
            .notes
            .field(&id, "Comment", "", Mode::TextArea(3), p, cx);
        let raw = input.read(cx).value().to_owned();
        let caret = input.read(cx).selection().start;
        let before = &raw[..caret];
        // Each option is what to show, what is typed in its place, and from where.
        let mut options = vec![];
        let mention = task_mention_at(before, &self.board.spaces)
            .map(|(space, start, q)| (space.id.clone(), space.name.clone(), start, q));
        if mention.is_none() {
            self.article().lookup.active = None;
        }
        if let Some((space, name, start, q)) = mention {
            let q = q.to_lowercase();
            if !self.demo
                && let Some(generation) = self.article().lookup.begin(&space, start)
            {
                let ws = space.clone();
                let key = base(&self.path).to_owned();
                run(
                    self.profile.clone(),
                    cx,
                    move |api| async move {
                        let result = r::get_workspaces_id_tasks(&ws)
                            .query("status", "ongoing,blocked,notstarted")
                            .query("limit", 50)
                            .send(&api)
                            .await?;
                        Ok(result
                            .tasks
                            .unwrap_or_default()
                            .into_iter()
                            .filter_map(crate::records::summary)
                            .collect())
                    },
                    move |t, result, _| {
                        let Some(article) = t.pages.articles.get_mut(&key) else {
                            return;
                        };
                        if !article.lookup.accepts(generation) {
                            return;
                        }
                        match result {
                            Ok(tasks) => article.lookup.tasks = Some(tasks),
                            Err(e) if base(&t.path) == key => {
                                t.toast = Some(format!(
                                    "Could not read the tasks of {name}: {}",
                                    failure(&e)
                                ))
                            }
                            Err(_) => {}
                        }
                    },
                );
            }
            let tasks = self
                .pages
                .articles
                .get(base(&self.path))
                .and_then(|a| a.lookup.tasks.as_ref())
                .unwrap_or(&self.board.tasks);
            let mut named: Vec<_> = tasks
                .iter()
                .filter(|task| {
                    task.key.space == space
                        && matches!(task.status.as_str(), "ongoing" | "blocked" | "notstarted")
                        && (task.key.id.to_lowercase().contains(&q)
                            || task.title.to_lowercase().contains(&q))
                })
                .collect();
            named.sort_by_key(|task| task.status != "ongoing");
            for task in named.into_iter().take(6) {
                options.push((
                    format!("#{} {}", task.key.id, task.title),
                    format!("#{} ", task.key.id),
                    start,
                ));
            }
        } else if let Some((start, q)) = mention_at(before, '@') {
            let names = self.board.spaces.iter().map(|s| s.name.as_str());
            for name in named_first(names, q, |name| *name).into_iter().take(6) {
                options.push((format!("@{name}"), format!("@{name} "), start));
            }
        }
        let selected = self.article().mention.selection(before, options.len());
        if let Some(index) = selected {
            for (i, (label, next, start)) in options.iter().enumerate() {
                let field = input.clone();
                let next = next.clone();
                let start = *start;
                side = side.child(
                    chip(("mention", i), label.clone(), p, cx, move |_, w, cx| {
                        insert_mention(&field, start, &next, w, cx)
                    })
                    .when(index == i, |s| s.bg(rgb(p.hover))),
                );
            }
        }
        let submit = d.clone();
        let disabled = raw.trim().is_empty() || self.article().busy;
        let field = input.clone();
        side.child(column().relative().id("note-comment").capture_key_down(cx.listener(move |t,e:&KeyDownEvent,w,cx|{
            let key=e.keystroke.key.as_str();
            let cmd=e.keystroke.modifiers.platform || e.keystroke.modifiers.control;
            if cmd && key=="enter" {
                t.post_comment((*submit).clone(),cx)
            } else if e.keystroke.modifiers==gpui::Modifiers::default() && let Some(index)=selected {
                match key {
                    "up"|"down"|"escape" => t.article().mention.navigate(key,options.len()),
                    "enter"|"tab" => insert_mention(&field, options[index].2, &options[index].1, w, cx),
                    _=>return,
                }
            } else {return}
            cx.stop_propagation();
            cx.notify();
        })).child(input)
        .when(raw.is_empty(),|s|s.child(text(shortcut_hint!("Comment, @ a workspace to ping its agent, # after it for one of its tasks (", enter, " to send)"),13.,20.,p.muted).absolute().top(px(12.)).left(px(14.)).right(px(14.))))
        .child(button("comment", "Comment", p, cx, move |t, _, cx|t.post_comment((*d).clone(),cx)).tooltip(ui::tooltip::title("Comment"))
            .absolute().bottom(px(10.)).right(px(12.)).rounded_full().size(px(24.)).justify_center().bg(rgb(p.accent)).when(disabled,|d|d.opacity(0.3)).child(icon(r#"<path stroke-width="2.5" d="M5 10l7-7m0 0l7 7m-7-7v18"/>"#,16.,p.stage))))
    }
}

#[derive(Default)]
pub(super) struct MentionMenu {
    query: String,
    index: usize,
    dismissed: bool,
}
impl MentionMenu {
    fn selection(&mut self, raw: &str, count: usize) -> Option<usize> {
        if self.query != raw {
            self.query = raw.into();
            self.dismissed = false;
            self.index = 0;
        }
        self.index = self.index.min(count.saturating_sub(1));
        (count > 0 && !self.dismissed).then_some(self.index)
    }
    fn navigate(&mut self, key: &str, count: usize) {
        match key {
            "escape" => self.dismissed = true,
            "up" => self.index = (self.index + count - 1) % count,
            _ => self.index = (self.index + 1) % count,
        }
    }
}
#[test]
fn mention_navigation_follows_results() {
    let mut menu = MentionMenu::default();
    assert_eq!(menu.selection("@", 0), None);
    assert_eq!(menu.selection("@", 3), Some(0));
    menu.navigate("up", 3);
    assert_eq!(menu.selection("@", 3), Some(2));
    assert_eq!(menu.selection("@", 2), Some(1));
    menu.navigate("down", 2);
    assert_eq!(menu.selection("@", 2), Some(0));
    menu.navigate("escape", 2);
    assert_eq!(menu.selection("@", 2), None);
    assert_eq!(menu.selection("@s", 1), Some(0));
}
/// The `@` or `#` of a word being typed just before the caret, and what
/// follows it. None for one inside a word, such as `a#b`.
fn mention_at(before: &str, sigil: char) -> Option<(usize, &str)> {
    let start = before.rfind(sigil)?;
    let query = &before[start + sigil.len_utf8()..];
    let opens = before[..start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    (opens && query.chars().count() <= 40 && !query.contains(char::is_whitespace))
        .then_some((start, query))
}
/// A `#task` being typed right after a whole `@workspace`: the workspace,
/// where the `#` is and what follows it.
fn task_mention_at<'a, 'b>(
    before: &'a str,
    spaces: &'b [Space],
) -> Option<(&'b Space, usize, &'a str)> {
    let start = before.rfind('#')?;
    let query = &before[start + 1..];
    if query.len() > 40 || !query.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let head = before[..start].strip_suffix(' ')?;
    spaces
        .iter()
        .filter(|s| {
            !s.name.is_empty()
                && head
                    .strip_suffix(s.name.as_str())
                    .and_then(|head| head.strip_suffix('@'))
                    .is_some_and(|head| head.chars().next_back().is_none_or(char::is_whitespace))
        })
        // "Ops north" rather than "north".
        .max_by_key(|s| s.name.len())
        .map(|s| (s, start, query))
}
/// Those whose name holds the query, the ones that start with it first.
fn named_first<T>(
    items: impl Iterator<Item = T>,
    query: &str,
    name: impl Fn(&T) -> &str,
) -> Vec<T> {
    let query = query.to_lowercase();
    let mut found: Vec<T> = items
        .filter(|item| name(item).to_lowercase().contains(&query))
        .collect();
    found.sort_by_key(|item| !name(item).to_lowercase().starts_with(&query));
    found
}
/// Types `with` over what was typed from `start` up to the caret, keeping what follows.
fn insert_mention(field: &Entity<Editor>, start: usize, with: &str, w: &mut Window, cx: &mut Cx) {
    field.update(cx, |e, cx| {
        let caret = e.selection().start;
        e.type_over(start..caret, with, cx);
        w.focus(&e.focus_handle(cx), cx)
    })
}
#[test]
fn a_mention_is_the_word_before_the_caret() {
    assert_eq!(mention_at("@fie", '@'), Some((0, "fie")));
    assert_eq!(mention_at("see #", '#'), Some((4, "")));
    assert_eq!(mention_at("é\n@Obs", '@'), Some((3, "Obs")));
    for none in ["a#b", "##x", "#done now", "plain", ""] {
        assert_eq!(mention_at(none, '#'), None, "{none}");
    }
    assert_eq!(mention_at(&format!("#{}", "x".repeat(41)), '#'), None);
    let names = ["Deep north", "North", "South"];
    let found = named_first(names.into_iter(), "north", |name| name);
    assert_eq!(found, ["North", "Deep north"]);
}
#[test]
fn a_task_is_named_after_a_whole_workspace() {
    let spaces: Vec<Space> = ["north", "Ops north"]
        .iter()
        .map(|name| Space {
            id: (*name).into(),
            name: (*name).into(),
            ..Default::default()
        })
        .collect();
    let (space, start, query) = task_mention_at("hi @Ops north #t1", &spaces).unwrap();
    assert_eq!((space.id.as_str(), start, query), ("Ops north", 14, "t1"));
    assert_eq!(task_mention_at("@north #", &spaces).unwrap().2, "");
    for none in [
        "@south #t",
        "a@north #t",
        "@north#t",
        "@north #t-1",
        "@north #t ",
    ] {
        assert!(task_mention_at(none, &spaces).is_none(), "{none}");
    }
}
pub(super) fn mention_targets(text: &str, spaces: &[Space]) -> Vec<(Space, Option<String>)> {
    let whole =
        |tail: &str| !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-');
    let mut targets = vec![];
    for s in spaces {
        let mut found = false;
        let mut ids = HashSet::new();
        for (start, _) in text.match_indices(&format!("@{}", s.name)) {
            if start > 0 && !text[..start].ends_with(char::is_whitespace) {
                continue;
            }
            let named = &text[start + 1..];
            let tail = &named[s.name.len()..];
            // "Ops" inside "@Ops north" names the longer workspace only.
            let longer = spaces.iter().any(|o| {
                o.name.len() > s.name.len()
                    && named.strip_prefix(o.name.as_str()).is_some_and(whole)
            });
            if !whole(tail) || longer {
                continue;
            }
            found = true;
            if let Some(raw) = tail.strip_prefix(" #") {
                let id = raw
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or_default();
                if !id.is_empty() && !raw[id.len()..].starts_with(['-', '_']) && ids.insert(id) {
                    targets.push((s.clone(), Some(id.into())))
                }
            }
        }
        if found && ids.is_empty() {
            targets.push((s.clone(), None))
        }
    }
    targets
}
#[test]
fn mention_requires_an_explicit_task() {
    let board = Board::demo();
    let targets = mention_targets(
        "mail@Observatory @Observatory #t0 @Observatory #t0 @Observatory-north!",
        &board.spaces,
    );
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].1.as_deref(), Some("t0"));
    assert!(targets[1].1.is_none());
}

#[test]
fn a_longer_workspace_name_is_not_also_its_prefix() {
    let spaces: Vec<Space> = ["Ops", "Ops north"]
        .iter()
        .map(|name| Space {
            id: (*name).into(),
            name: (*name).into(),
            ..Default::default()
        })
        .collect();
    let named = |text| {
        mention_targets(text, &spaces)
            .into_iter()
            .map(|(s, _)| s.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(named("@Ops north please"), ["Ops north"]);
    assert_eq!(named("@Ops north #t1"), ["Ops north"]);
    assert_eq!(named("@Ops northern"), ["Ops"]);
    assert_eq!(named("@Ops, @Ops north"), ["Ops", "Ops north"]);
}

fn related_status(s: &str) -> &'static str {
    match s {
        "notstarted" => "Not started",
        "ongoing" => "Ongoing",
        "blocked" => "Blocked",
        "completed" | "done" => "Completed",
        "rejected" => "Rejected",
        _ => "",
    }
}
#[test]
fn related_task_labels() {
    for (status, label) in [
        ("notstarted", "Not started"),
        ("ongoing", "Ongoing"),
        ("blocked", "Blocked"),
        ("done", "Completed"),
        ("completed", "Completed"),
        ("rejected", "Rejected"),
        ("", ""),
    ] {
        assert_eq!(related_status(status), label)
    }
}
