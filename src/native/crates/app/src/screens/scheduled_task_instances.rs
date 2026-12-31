// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V023 · A schedule owns instances in its workspace even when opened from a filtered list.
use super::*;

fn paths(url: &str, parent: &str) -> Option<(Key, String, String)> {
    let path = base(url).strip_suffix("/instances")?;
    let key = Key::from_path(path)?;
    let team = path
        .strip_prefix("/teams/")
        .and_then(|v| v.split_once('/'))
        .map_or("", |p| p.0);
    let prefix = if team.is_empty() {
        String::new()
    } else {
        format!("/teams/{team}")
    };
    let back = if path.contains("/workspaces/") {
        format!(
            "{prefix}/workspaces/{}",
            if parent.is_empty() {
                &key.space
            } else {
                parent
            }
        )
    } else {
        path.rsplitn(3, '/').nth(2)?.to_string()
    };
    let suffix = url.split_once('?').map_or("", |(_, q)| q);
    Some((
        key,
        format!("{back}{}{suffix}", if suffix.is_empty() { "" } else { "?" }),
        team.into(),
    ))
}
fn strip_note(s: &str) -> &str {
    for (i, _) in s.match_indices("\n\n") {
        let line = s[i + 2..]
            .lines()
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_ascii_lowercase()
            .replace('-', " ");
        if line.starts_with("self learning loop note") || line.starts_with("self learning loop:") {
            return s[..i].trim();
        }
    }
    s
}
fn recent<'a>(data: &'a Value, id: &str) -> Vec<&'a Value> {
    let mut items = list(data, "tasks")
        .iter()
        .filter(|v| string(v, "parentId") == id)
        .collect::<Vec<_>>();
    items.sort_by(|a, b| string(b, "createdAt").cmp(string(a, "createdAt")));
    items
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let Some((key, _, team)) = paths(&t.path, "") else {
        return hint("Schedule not found", p);
    };
    let ws = t.board.space(&key.space);
    let parent = ws.map_or("", |s| &s.parent);
    let (_, back, _) = paths(&t.path, parent).unwrap();
    let name = ws.map_or(&key.space, |s| &s.name).clone();
    let demo = json!({"tasks":[{"id":key.id,"title":"Compare nightly observations","cronSchedule":"0 9 * * *","body":"Check the northern field for outliers before the next calibration."},
    {"id":"t2","parentId":key.id,"status":"completed","createdAt":"2026-12-30T09:00:00Z"},{"id":"t3","parentId":key.id,"status":"ongoing","createdAt":"2026-12-31T09:00:00Z"}]});
    let space = key.space.clone();
    let scope = team.clone();
    let Some(data) = t.load(
        demo,
        move |api| async move {
            if scope.is_empty() {
                Ok(json!(r::get_workspaces_id_tasks(&space).send(&api).await?))
            } else {
                Ok(json!(r::get_teams_team_id_tasks(&scope).send(&api).await?))
            }
        },
        cx,
    ) else {
        return t.pending(p);
    };
    let mut page = scroll("instances").p(px(16.)).gap(px(16.)).child(
        actions()
            .child(link("‹ Back to tasks", back, p, cx))
            .child(caption(name, p)),
    );
    let Some(task) = list(&data, "tasks")
        .iter()
        .find(|v| string(v, "id") == key.id)
    else {
        return column().child(page.child(hint("Schedule not found", p)));
    };
    let schedule = string(task, "cronSchedule");
    let mut meta = actions().child(caps(&format!("Runs {schedule}"), p.quiet));
    if task["status"] == "paused" {
        meta = meta.child(link("Paused · Review paused work", "/tasks/paused", p, cx))
    } else if team.is_empty() {
        meta = meta.child(link(
            "Edit",
            format!("/workspaces/{}/tasks/{}/edit", key.space, key.id),
            p,
            cx,
        ))
    }
    page = page
        .child(heading(string(task, "title").to_owned(), small, p))
        .child(meta);
    let body = strip_note(string(task, "body")).to_owned();
    if !body.is_empty() {
        if t.work.get("show") != "yes" {
            page = page.child(
                button("body", "Expand description", p, cx, |t, _, _| {
                    t.work.set("show", "yes")
                })
                .child(text(body, 13., 20., p.button).truncate()),
            )
        } else {
            let raw = t.work.get("raw") == "yes";
            let display = document(&body, raw, p, cx);
            page = page.child(
                card(p)
                    .p(px(12.))
                    .gap(px(10.))
                    .child(
                        actions()
                            .child(chip("MD", !raw, p, cx, move |t, _, _| {
                                t.work.set("raw", if raw { "" } else { "yes" })
                            }))
                            .child(chip("Copy", false, p, cx, move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(body.clone()))
                            }))
                            .child(chip("Collapse", false, p, cx, |t, _, _| {
                                t.work.set("show", "")
                            })),
                    )
                    .child(display),
            );
        }
    }
    let mut files = actions();
    for a in list(task, "attachments") {
        let file = Attachment {
            id: string(a, "id").into(),
            filename: string(a, "filename").into(),
            mime: string(a, "mimeType").into(),
            ..Default::default()
        };
        let owner = key.clone();
        files = files.child(chip(
            file.filename.clone(),
            false,
            p,
            cx,
            move |t, _, cx| t.file(owner.clone(), file.clone(), cx),
        ))
    }
    let items = recent(&data, &key.id);
    page = page.child(files).child(
        row()
            .gap(px(8.))
            .child(caps("Recent Instances", p.ink))
            .child(badge(items.len(), p)),
    );
    if items.is_empty() {
        page = page.child(
            card(p)
                .p(px(24.))
                .child(caption("No instances yet", p))
                .child(hint("This scheduled task hasn't run yet.", p)),
        )
    }
    for item in items {
        let id = string(item, "id");
        let route = if team.is_empty() {
            format!("/workspaces/{}/tasks/{id}", key.space)
        } else {
            format!("/teams/{team}/tasks/active/{}/{id}", key.space)
        };
        let date = string(item, "createdAt");
        page = page.child(
            button(
                route.clone(),
                format!("Open {id}"),
                p,
                cx,
                move |t, _, _| t.visit(route.clone()),
            )
            .p(px(12.))
            .border_1()
            .border_color(rgb(p.line))
            .gap(px(12.))
            .child(caption(date.to_owned(), p).flex_1())
            .child(hint(string(item, "status").to_owned(), p))
            .child(hint(format!("#{id}"), p)),
        );
    }
    column().min_h_0().flex_1().child(page)
}
#[test]
fn schedule_paths() {
    let (k, back, team) = paths("/teams/a/tasks/scheduled/b/c/instances?sort=date", "").unwrap();
    assert_eq!(
        (k.space.as_str(), k.id.as_str(), team.as_str()),
        ("b", "c", "a")
    );
    assert_eq!(back, "/teams/a/tasks/scheduled?sort=date");
    assert_eq!(
        paths("/workspaces/f/tasks/x/instances", "w").unwrap().1,
        "/workspaces/w"
    );
    assert!(paths("/tasks/active", "").is_none());
    assert_eq!(strip_note("Run\n\n[Self-Learning Loop Note]\nText"), "Run");
    assert_eq!(strip_note("Run\n\nNow"), "Run\n\nNow");
    let data = json!({"tasks":[{"id":"1","parentId":"w","createdAt":"a"},{"parentId":"z"},{"id":"2","parentId":"w","createdAt":"b"}]});
    assert_eq!(recent(&data, "w").len(), 2);
    assert_eq!(recent(&data, "w")[0]["id"], "2");
}
