// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV014. Keep team reads separate even if a personal note has the same id.
use super::{pano::*, *};
async fn get(api: &Api, team: &str, id: &str) -> Result<Doc> {
    let response = r::get_teams_team_id_pano_doc_id(team, id).send(api).await?;
    team_pano::shared_note(response.doc.ok_or_else(missing)?)
}
impl Desktop {
    pub(super) fn team_banner(&self, p: Palette, cx: &Cx) -> Div {
        let team = self.team();
        let id = team.trim_start_matches("/teams/");
        let name = self
            .connection
            .teams
            .iter()
            .find(|s| s.0 == id)
            .map_or(if self.demo { "Sky survey" } else { id }, |s| &s.1);
        let settings = format!("{team}/settings");
        row()
            .w_full()
            .h(px(30.))
            .flex_none()
            .px(px(16.))
            .gap(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                text(format!("Viewing {name} (read-only)"), 11., 16., p.button)
                    .flex_1()
                    .truncate(),
            )
            .child(
                button("manage-team", "Manage", p, cx, move |t, _, _| {
                    t.visit(settings.clone())
                })
                .child(text("Manage", 11., 16., p.quiet).font_weight(FontWeight::SEMIBOLD)),
            )
            .child(
                button("back-me", "Back to Me", p, cx, |t, _, _| {
                    t.visit("/pano".into())
                })
                .child(text("Back to Me", 11., 16., p.quiet).font_weight(FontWeight::SEMIBOLD)),
            )
    }
    pub(super) fn team_doc(&mut self, p: Palette, w: &Window, cx: &mut Cx) -> Div {
        let key = base(&self.path).to_string();
        let team = self.team().trim_start_matches("/teams/").to_owned();
        let id = key.rsplit('/').next().unwrap_or_default().to_owned();
        let wide = width(self, w) >= 1024.;
        let back = format!("/teams/{team}/pano");
        let a = self.pages.articles.entry(key.clone()).or_default();
        if !a.loading && a.revision != Some(self.pages.revision) {
            a.revision = Some(self.pages.revision);
            if self.demo {
                a.doc = team_pano::examples()
                    .into_iter()
                    .find(|d| d.id.as_ref() == Some(&id))
                    .or_else(|| team_pano::examples().into_iter().next())
            } else {
                a.loading = true;
                let target = key.clone();
                run(
                    self.profile.clone(),
                    cx,
                    move |api| async move { get(&api, &team, &id).await },
                    move |t, result, _| {
                        let Some(a) = t.pages.articles.get_mut(&target) else {
                            return;
                        };
                        a.loading = false;
                        match result {
                            Ok(note) => {
                                a.doc = Some(note);
                                a.error = None
                            }
                            Err(e) => {
                                a.doc = None;
                                a.error = Some(failure(&e));
                            }
                        }
                    },
                )
            }
        }
        let mut bar = row()
            .w_full()
            .child(
                button("team-pano", "Pano", p, cx, move |t, _, _| {
                    t.visit(back.clone())
                })
                .child(caps("← Pano", p.quiet).font_weight(FontWeight::BLACK)),
            )
            .child(fill());
        if wide && a.doc.is_some() {
            bar = bar.child(pano_doc::doc_action(
                "enlarge",
                if a.enlarged { "Reduce" } else { "Enlarge" },
                p,
                cx,
                |t, _, _| {
                    let a = t.pages.articles.entry(base(&t.path).into()).or_default();
                    a.enlarged = !a.enlarged
                },
            ))
        }
        let error = a.error.clone();
        let narrow = w.viewport_size().width < px(1024.);
        let mut page = column()
            .p(px(if narrow { 24. } else { 16. }))
            .when(narrow || self.collapsed, |page| page.pb(px(56.)))
            .flex_none()
            .gap(px(24.))
            .child(bar);
        if let Some(d) = a.doc.clone() {
            page = page.child(self.note_reader(d, true, p, w, cx))
        } else if let Some(msg) = error {
            page = page.child(chip("retry", format!("{msg}   Retry"), p, cx, |t, _, _| {
                t.pages.refresh()
            }))
        } else {
            page = page.child(text("Loading the note…", 11., 16., p.quiet))
        }
        let banner = self.team_banner(p, cx);
        let (upper, lower) = if w.viewport_size().width < px(1024.) {
            (Some(banner), None)
        } else {
            (None, Some(banner))
        };
        let handle = self.scrolls.entry(key.clone()).or_default();
        column()
            .h_full()
            .flex_1()
            .min_w_0()
            .children(upper)
            .child(
                column()
                    .id(key)
                    .flex_1()
                    .min_h_0()
                    .track_scroll(handle)
                    .overflow_y_scroll()
                    .child(page),
            )
            .children(lower)
    }
}

#[tokio::test]
#[ignore = "requires the isolated pinned server with Teams enabled"]
async fn live_team_pano() {
    let api = kanban_board::test_api().await;
    let team = r::post_teams(&r::TeamNameRequest {
        name: Some(format!("Survey {}", chrono::Utc::now().timestamp())),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    let tid = team.id.unwrap();
    let version = team.version.unwrap();
    let file = r::PanoUpload {
        filename: Some("notes.txt".into()),
        mime_type: Some("text/plain".into()),
        data: Some("YWJj".into()),
        ..Default::default()
    };
    let d = save(
        &api,
        "new",
        r::SavePanoDocRequest {
            title: Some("Survey".into()),
            markdown: Some("[notes](notes.txt)".into()),
            files: Some(vec![file]),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let id = d.id.unwrap();
    pano_doc::share(&api, &id, &tid, version, false)
        .await
        .unwrap();
    assert!(
        team_pano::list(&api, &tid)
            .await
            .unwrap()
            .iter()
            .any(|d| d.id.as_ref() == Some(&id))
    );
    let note = get(&api, &tid, &id).await.unwrap();
    let files = note.files.unwrap();
    assert_eq!(
        r::get_teams_team_id_pano_doc_id_files_file_id(&tid, &id, files[0].id.as_ref().unwrap())
            .send(&api)
            .await
            .unwrap(),
        b"abc"
    );
    let version = r::get_teams_team_id(&tid)
        .send(&api)
        .await
        .unwrap()
        .version
        .unwrap();
    pano_doc::share(&api, &id, &tid, version, true)
        .await
        .unwrap();
    assert!(get(&api, &tid, &id).await.is_err());
    r::delete_pano_id(&id).send(&api).await.unwrap();
}
