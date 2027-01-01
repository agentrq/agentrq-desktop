// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use ::core::prelude::v1::test;
#[gpui::test]
fn team_board_moves_a_card_with_the_keyboard(cx: &mut gpui::TestAppContext) {
    let (page, cx) = cx.add_window_view(|_, _| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            super::super::team_project::render,
            "/teams/red/projects/design?tab=issues&view=board",
            "p",
            true,
            false,
        )
    });
    cx.simulate_resize(gpui::size(px(1280.), px(800.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let handle = page.read(cx).issue_handles["i0"].clone();
        w.focus(&handle, cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("shift-f10");
    cx.update(|_, cx| assert_eq!(page.read(cx).choices["moving"], "i0"));
    cx.simulate_keystrokes("end enter");
    cx.update(|_, cx| {
        let p = page.read(cx);
        assert!(!p.choices.contains_key("moving"));
        assert_eq!(p.data["issues"]["issues"][0]["status"], "rejected");
    });
}
#[gpui::test]
fn team_project_forms_keep_the_view_and_close_the_innermost_menu_first(
    cx: &mut gpui::TestAppContext,
) {
    let (page, cx) = cx.add_window_view(|_, _| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            super::super::team_projects::render,
            "/teams/red/projects",
            "p",
            true,
            false,
        )
    });
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.update(|w, cx| {
        page.update(cx, |p, cx| {
            p.set_mode("create");
            cx.notify()
        });
        w.draw(cx).clear(cx);
        let p = page.read(cx);
        assert!(p.dialog_focus.is_some());
        assert!(p.fields.contains_key("q"));
        assert!(p.fields.contains_key("name"));
    });
    cx.simulate_keystrokes("s k y enter");
    cx.update(|w, cx| {
        page.update(cx, |p, cx| {
            assert_eq!(p.value("name", cx), "sky");
            assert!(p.message.contains("Demo mode"));
            p.choices.insert("menu".into(), "priority".into());
            cx.notify()
        });
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(page.read(cx).mode, "create"));
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(page.read(cx).mode.is_empty());
        assert!(page.read(cx).dialog_focus.is_none());
    });
}

#[gpui::test]
fn team_issue_description_opens_in_the_description_field(cx: &mut gpui::TestAppContext) {
    let (page, cx) = cx.add_window_view(|_, _| {
        let mut p = Page::new(
            gpui::WeakEntity::new_invalid(),
            super::super::team_issue::render,
            "/teams/red/issues/DES-12",
            "p",
            true,
            false,
        );
        p.set_mode("describe");
        p
    });
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let p = page.read(cx);
        assert!(p.dialog_focus.is_some());
        use gpui::Focusable;
        assert!(p.fields["description"].focus_handle(cx).is_focused(w));
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(page.read(cx).mode.is_empty()));
}

#[gpui::test]
fn a_reload_keeps_the_confirmation(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let page = cx.new(|_| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            |_, _| gpui::div(),
            "/account",
            "p",
            false,
            false,
        )
    });
    page.update(cx, |page, cx| {
        page.data = json!({"user":{"id":"u"}, "billing":{}, "teams":[]});
        page.invalidate("billing");
        assert_eq!(page.data, json!({"user":{"id":"u"}, "teams":[]}));
        page.refresh();
        assert_eq!(page.data, json!({"user":{"id":"u"}}));
        let data = page.read("x", Value::Null, |_, _| async { Ok(Value::Null) }, cx);
        assert!(data.is_none());
        assert_eq!(page.message, "Saved");
    });
}
#[gpui::test]
fn failed_writes_preserve_edits_and_refresh_versions(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let page = cx.new(|_| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            |_, _| gpui::div(),
            "/teams/t/settings",
            "p",
            false,
            false,
        )
    });
    page.update(cx, |p, cx| {
        p.data = json!({"user":{"id":"me"},"team":{"version":4},"members":[]});
        p.set_mode("edit");
        p.field("name", "Team name", "First", cx);
        p.area("description", "Description", "Old", cx);
        assert!(!p.edited("name", cx));
        assert!(!p.edited("missing", cx));
        p.fields["name"].update(cx, |e, cx| e.set_value("My draft", cx));
        assert!(p.edited("name", cx));
        for error in [
            Error::Timeout,
            Error::Http(400, json!({"error":"Rejected"})),
            Error::Http(409, json!({})),
        ] {
            p.failed(error);
            assert!(!p.error.is_empty());
            assert_eq!(p.data["team"]["version"], 4);
            assert_eq!(p.value("name", cx), "My draft");
        }
        let stale = || Error::Http(409, json!({"conflict":true,"version":5}));
        p.team_changed = true;
        p.failed(stale());
        assert!(!p.team_changed);
        assert_eq!(p.data, json!({"user":{"id":"me"}}));
        assert!(p.error.is_empty());
        assert!(!p.message.is_empty());
        assert_eq!(p.mode, "edit");
        p.field("name", "Team name", "Theirs", cx);
        p.area("description", "Description", "Remote", cx);
        assert_eq!(p.value("description", cx), "Remote");
        assert_eq!(p.value("name", cx), "My draft");
        assert_eq!(p.originals["name"], "First");
        p.set_mode("delete");
        p.field("confirm", "Confirmation", "First", cx);
        p.failed(stale());
        assert!(p.mode.is_empty());
        assert!(p.fields.is_empty());
        p.path = "/teams/t/issues/KEY-5".to_string();
        p.data["detail"] = json!({"issue":{"version":4}});
        p.set_mode("edit");
        p.failed(stale());
        assert_eq!(p.data["detailConflict"], true);
        assert_eq!(p.data["detail"]["issue"]["version"], 4);
        p.reload_team();
        assert_eq!(p.mode, "edit");
        assert!(p.data.get("detailConflict").is_none());
    })
}
#[test]
fn recovery_pages() {
    let target = |v| landing(&serde_json::from_value(v).unwrap());
    let removed = json!({"addons":["authn","stripe"],"closed":{"pages":["/settings"]}});
    assert!(membership_closed(&removed));
    assert_eq!(target(removed), Some("/settings"));
    assert!(!membership_closed(&demo_user()));
    assert_eq!(target(json!({"closed":{},"noAccount":{}})), None);
    assert_eq!(
        target(json!({"addons":["stripe"],"closed":{}})),
        Some("/billing")
    );
    assert_eq!(
        target(
            json!({"addons":["authn","stripe"],"closed":{},"noAccount":{"pages":["https://example.org"]}})
        ),
        Some("/no-organization")
    );
    assert_eq!(
        target(json!({"addons":["authn"],"noAccount":{},"license":{"locked":true}})),
        Some("/license-locked")
    );
}
#[test]
fn gates() {
    for id in [
        "AV001", "AV004", "AV005", "AV006", "AV007", "AV008", "AV009", "AV010", "AV013", "AV016",
        "AV017",
    ] {
        assert!(!enabled(id, &json!({})));
        assert!(enabled(id, &demo_user()))
    }
    assert!(!enabled("AV006", &json!({"addons":["projects"]})));
    assert!(!enabled("AV004", &json!({"addons":["teams"]})));
    assert!(enabled("V005", &Value::Null))
}
#[test]
fn callback_query() {
    assert_eq!(query("/auth?code=a%2Bb+c&code=x#z", "code"), "a+b c");
    assert_eq!(query("/auth#?code=x", "code"), "")
}
#[test]
fn errors() {
    assert_eq!(
        explain(Error::Http(403, json!({"error":{"message":"Denied"}}))),
        "Denied"
    );
    assert_eq!(
        explain(Error::Http(404, Value::Null)),
        "Server returned HTTP 404"
    );
    assert!(explain(Error::Timeout).contains("connection"));
    assert_eq!(explain(Error::Expired), "session expired")
}
