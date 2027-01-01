// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Document requests, draft recovery and diagram interaction.
use super::*;

#[tokio::test]
async fn personal_note_round_trip_and_refusals() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        let (status, body) = match (req.method.as_str(), req.target.as_str()) {
            ("GET", "/api/v1/pano") => ("200 OK", r#"{"docs":[{"id":"d"}]}"#),
            ("POST", "/api/v1/pano") | ("GET", "/api/v1/pano/d") => (
                "200 OK",
                r#"{"doc":{"id":"d","title":"Plan","markdown":"- [ ] Review","version":7}}"#,
            ),
            ("PUT", "/api/v1/pano/d") => {
                let data: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                if data["version"] == 7 && data["markdown"] == "- [x] Review" {
                    ("200 OK", r#"{"doc":{"id":"d","version":8}}"#)
                } else {
                    ("409 Conflict", "{}")
                }
            }
            ("POST", "/api/v1/pano/d/comments") => ("200 OK", r#"{"comment":{"body":"Ready"}}"#),
            ("GET", "/api/v1/pano/d/files/f") => ("200 OK", "contents"),
            ("GET", "/api/v1/pano/d/shares") => ("200 OK", r#"{"shares":[{"teamId":"t"}]}"#),
            ("PUT", "/api/v1/pano/d/shares/t") => ("200 OK", r#"{"teamId":"t"}"#),
            ("DELETE", "/api/v1/pano/d/shares/t?version=4") => ("200 OK", "{}"),
            ("DELETE", "/api/v1/pano/d") => ("204 No Content", ""),
            _ => ("403 Forbidden", r#"{"error":{"message":"Access denied"}}"#),
        };
        reply(status, &[], body)
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let draft = r::SavePanoDocRequest {
        title: Some("Plan".into()),
        markdown: Some("- [ ] Review".into()),
        ..Default::default()
    };
    assert_eq!(
        save(&api, "new", draft).await.unwrap().id.as_deref(),
        Some("d")
    );
    let list = r::get_pano().send(&api).await.unwrap().docs.unwrap();
    let id = list[0].id.as_deref().unwrap();
    let d = read(&api, id).await.unwrap();
    let item = items(d.markdown.as_deref().unwrap()).remove(0);
    apply_item(&api, id, d.clone(), item, ItemEdit::Toggle, None, true)
        .await
        .unwrap();
    assert!(classify(&save(&api, id, body(&d)).await.unwrap_err()).0);
    comment(&api, id, "Ready".into()).await.unwrap();
    assert_eq!(
        r::get_pano_id_files_file_id(id, "f")
            .send(&api)
            .await
            .unwrap(),
        b"contents"
    );
    share(&api, id, "t", 3, false).await.unwrap();
    let shares = r::get_pano_id_shares(id)
        .send(&api)
        .await
        .unwrap()
        .shares
        .unwrap();
    assert_eq!(shares[0].team_id.as_deref(), Some("t"));
    share(&api, id, "t", 4, true).await.unwrap();
    for err in [
        comment(&api, "private", "Draft".into()).await.unwrap_err(),
        r::delete_pano_id("private").send(&api).await.unwrap_err(),
    ] {
        assert_eq!(failure(&err), "Access denied");
    }
    r::delete_pano_id(id).send(&api).await.unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 14);
    let payload = |i: usize| serde_json::from_slice::<serde_json::Value>(&seen[i].body).unwrap();
    assert_eq!(payload(0)["title"], "Plan");
    assert_eq!(payload(6)["body"], "Ready");
    assert_eq!(payload(8)["version"], 3);
}

#[tokio::test]
async fn failed_conflict_reload_preserves_draft_until_success() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| match req.target.as_str() {
        "/api/v1/pano/d" => reply("200 OK", &[], r#"{"doc":{"id":"d","version":9}}"#),
        _ => reply(
            "500 Internal Server Error",
            &[],
            r#"{"error":{"message":"Try again"}}"#,
        ),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let mut a = Article {
        editing: true,
        conflict: true,
        busy: true,
        draft_version: Some(7),
        files: vec![r::PanoUpload::default()],
        ..Default::default()
    };
    assert!(a.finish_reload(read(&api, "unavailable").await).is_none());
    assert_eq!(a.error.as_deref(), Some("Try again"));
    assert!(a.editing && a.conflict && !a.busy);
    assert_eq!(a.draft_version, Some(7));
    assert_eq!(a.files.len(), 1);
    assert_eq!(
        a.finish_reload(read(&api, "d").await).unwrap().version,
        Some(9)
    );
    assert_eq!(a.doc.unwrap().version, Some(9));
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn note_upload_checks_limits_before_sending_and_preserves_the_file_on_refusal() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| match (req.method.as_str(), req.target.as_str()) {
        ("GET", "/api/v1/auth/user") => {
            reply("200 OK", &[], r#"{"attachmentLimits":{"fileBytes":3}}"#)
        }
        ("POST", "/api/v1/pano/d/attachments") => reply("200 OK", &[], r#"{"attachments":[]}"#),
        _ => reply(
            "403 Forbidden",
            &[],
            r#"{"error":{"message":"Not shared"}}"#,
        ),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let mut files = [r::PanoUpload {
        filename: Some("a.txt".into()),
        mime_type: Some("text/plain".into()),
        data: Some("YWJjZA==".into()),
        ..Default::default()
    }];
    assert!(matches!(
        attach(&api, "d", &files).await,
        Err(Error::TooLarge)
    ));
    assert_eq!(server.requests().len(), 1);
    files[0].data = Some("YWJj".into());
    assert_eq!(
        failure(&attach(&api, "private", &files).await.unwrap_err()),
        "Not shared"
    );
    attach(&api, "d", &files).await.unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 5);
    assert_eq!(seen[2].body, seen[4].body);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&seen[4].body).unwrap()["files"][0]["data"],
        "YWJj"
    );
}

#[gpui::test]
fn pano_diagram_controls_survive_redraws(cx: &mut gpui::TestAppContext) {
    fn tree(cx: &mut gpui::VisualTestContext) -> serde_json::Value {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap()
        })
    }
    fn activate(cx: &mut gpui::VisualTestContext, name: &str) {
        for _ in 0..tree(cx)["frame"]["tab_stop_count"].as_u64().unwrap() {
            cx.simulate_keystrokes("tab");
            let frame = tree(cx);
            if let Some(key) = frame["gpui_focus"].as_str()
                && frame["nodes"][key]["aria"]["label"] == name
            {
                let keystroke = gpui::Keystroke::parse("enter").unwrap();
                cx.simulate_event(gpui::KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                });
                cx.simulate_event(gpui::KeyUpEvent { keystroke });
                return;
            }
        }
        panic!("missing diagram action {name}");
    }
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/pano/example".into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |t, cx| {
            t.article().doc.as_mut().unwrap().markdown = Some("```math\nx^2\n```".into());
            cx.notify()
        });
    });
    assert!(tree(cx).to_string().contains("Zoom in"));
    activate(cx, "Code");
    assert!(!tree(cx).to_string().contains("Zoom in"));
    cx.simulate_keystrokes("left");
    assert!(tree(cx).to_string().contains("Zoom in"));
    activate(cx, "Expand");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(app.read(cx).panel));
}
