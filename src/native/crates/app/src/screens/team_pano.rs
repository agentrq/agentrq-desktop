// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV015. A team's list only shows the papers shared with that team.
use super::{pano::*, *};

pub(super) fn shared_note(record: r::TeamPanoDoc) -> Result<Doc> {
    let mut doc: Doc = serde_json::from_value(serde_json::to_value(record)?)?;
    doc.comments = None;
    doc.tasks = None;
    Ok(doc)
}
pub(super) fn examples() -> Vec<Doc> {
    demo()
        .into_iter()
        .take(2)
        .enumerate()
        .map(|(i, mut doc)| {
            doc.additional
                .insert("ownerName".into(), json!(["Kai Patel", "Ola Chen"][i]));
            doc.comments = None;
            doc.tasks = None;
            doc
        })
        .collect()
}
pub(super) async fn list(api: &Api, team: &str) -> Result<Vec<Doc>> {
    r::get_teams_team_id_pano(team)
        .send(api)
        .await?
        .docs
        .unwrap_or_default()
        .into_iter()
        .map(shared_note)
        .collect()
}
impl Desktop {
    pub(super) fn team_notes(&mut self, p: Palette, w: &Window, cx: &mut Cx) -> Div {
        let team = self.team().trim_start_matches("/teams/").to_owned();
        let route = base(&self.path).to_owned();
        let size = width(self, w);
        let state = self.pages.shared.entry(team.clone()).or_default();
        if !state.loading && (!state.loaded || state.revision != self.pages.revision) {
            state.revision = self.pages.revision;
            if self.demo {
                state.docs = examples();
                state.loaded = true
            } else {
                state.loading = true;
                let target = team.clone();
                run(
                    self.profile.clone(),
                    cx,
                    move |api| async move { list(&api, &target).await },
                    move |t, res, _| {
                        let state = t.pages.shared.entry(team).or_default();
                        state.loading = false;
                        state.loaded = true;
                        match res {
                            Ok(docs) => {
                                state.docs = docs;
                                state.error = None
                            }
                            Err(e) => {
                                state.docs.clear();
                                state.error = Some(failure(&e))
                            }
                        }
                    },
                )
            }
        }
        let mut body = column().flex_none().px(px(16.)).pb(px(
            if w.viewport_size().width < px(1024.) || self.collapsed {
                56.
            } else {
                40.
            },
        ));
        if let Some(err) = &state.error {
            body = body.child(chip("retry", format!("{err}   Retry"), p, cx, |t, _, _| {
                t.pages.refresh()
            }))
        } else if !state.loaded {
            body = body.child(text("Loading the Pano…", 11., 16., p.muted))
        } else if state.docs.is_empty() {
            body=body.child(text("Nothing shared yet. A member shares one of their docs from its page on their Pano.",11.,16.,p.quiet))
        } else {
            let cols = columns(size);
            let section =
                self.sections
                    .rows("team-pano", state.docs.len().div_ceil(cols), 288., 28.);
            body = body.child(layout(section, cols, |index| {
                let d = state.docs.get(index)?;
                let id = d.id.as_deref()?;
                let target = format!("{route}/{id}");
                let color = paper(d.color.as_deref().unwrap_or_default());
                let name = owner(&self.board, d);
                let link = button(
                    target.clone(),
                    d.title.clone().unwrap_or_default(),
                    p,
                    cx,
                    move |t, _, _| t.visit(target.clone()),
                )
                .w_full()
                .flex_1()
                .flex_col()
                .min_h_0()
                .child(paper_body(d, true, p, cx))
                .child(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .h(px(49.))
                        .border_t_1()
                        .border_color(rgba(0x00000019))
                        .px(px(20.))
                        .child(
                            row()
                                .size(px(24.))
                                .rounded_full()
                                .justify_center()
                                .bg(rgb(p.rail))
                                .child(text(
                                    name.chars().next().unwrap_or('?').to_string(),
                                    10.,
                                    15.,
                                    p.button,
                                )),
                        )
                        .child(
                            text(format!("{name} · {}", stamp(d)), 11., 16.5, color.muted())
                                .truncate(),
                        ),
                );
                Some(sheet(color).h(px(288.)).child(link))
            }));
        }
        let banner = self.team_banner(p, cx);
        let (upper, lower) = if w.viewport_size().width < px(1024.) {
            (Some(banner), None)
        } else {
            (None, Some(banner))
        };

        let handle = self.scrolls.entry(route.clone()).or_default();
        column()
            .flex_1()
            .h_full()
            .min_w_0()
            .children(upper)
            .child(
                column()
                    .id(route)
                    .py(px(8.))
                    .track_scroll(handle)
                    .overflow_y_scroll()
                    .size_full()
                    .child(heading(
                        size,
                        "Docs your teammates shared with the team, to read.",
                        p,
                    ))
                    .child(body),
            )
            .children(lower)
    }
}
#[test]
fn keep_owner_without_private_threads() {
    let doc = shared_note(r::TeamPanoDoc {
        owner_name: Some("Sam".into()),
        comments: Some(vec![Default::default()]),
        tasks: Some(vec![Default::default()]),
        ..Default::default()
    })
    .unwrap();
    assert!(doc.tasks.is_none() && doc.comments.is_none());
    assert_eq!(owner(&Board::default(), &doc), "Sam");
    assert_eq!(examples().len(), 2);
}
