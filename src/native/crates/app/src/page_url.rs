// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

// Api validates the profile server and removes its query and fragment. Keep
// its installation prefix, even for a route beginning with a double slash.
// Only forward navigation state. Login, callback and invite parameters and
// nested redirects can all contain credentials.
fn web_url(api: &client::api::Api, path: &str) -> String {
    let (route, anchor) = path.split_once('#').unwrap_or((path, ""));
    let (page, query) = route.split_once('?').unwrap_or((route, ""));
    let mut url = format!(
        "{}/{}",
        api.server().trim_end_matches('/'),
        page.trim_start_matches('/')
    );
    let mut sep = '?';
    for pair in query.split('&') {
        let Some((key, value)) = client::form_urlencoded::parse(pair.as_bytes()).next() else {
            continue;
        };
        if matches!(
            key.as_ref(),
            "filter"
                | "fork"
                | "member"
                | "workspace"
                | "tab"
                | "edit"
                | "start"
                | "step"
                | "milestone"
                | "color"
                | "plan"
                | "region"
                | "chooseRegion"
                | "shortcut"
                | "webhook"
                | "joined"
                | "canceled"
                | "setup"
                | "ending"
                | "q"
        ) && !value.contains(['=', '?', '#', '&', '%'])
        {
            url.push(sep);
            url.push_str(pair);
            sep = '&';
        }
    }
    if !anchor.is_empty()
        && anchor
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        url.push('#');
        url.push_str(anchor);
    }
    url
}

impl Desktop {
    pub(crate) fn page_command(&mut self, cmd: system::Command, cx: &mut Context<Self>) {
        let Some(session) = cx.try_global::<terminal::SessionClient>() else {
            return;
        };
        let url = web_url(&session.0, &self.path);
        match cmd {
            system::Command::CopyUrl => {
                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                self.toast = Some(format!("Copied\n{url}"));
            }
            system::Command::OpenInBrowser => cx.open_url(&url),
            _ => {}
        }
    }
}

#[test]
fn address_is_local_to_the_profile_and_excludes_credentials() {
    let api =
        client::api::Api::new("https://private.example:8443/apps/rq/?token=secret#secret").unwrap();
    for (path, suffix) in [
        ("", "/"),
        (
            "tasks/active?filter=a%20b&member=j#top",
            "/tasks/active?filter=a%20b&member=j#top",
        ),
        ("//other.example/path", "/other.example/path"),
        (
            "/github/callback?code=secret&state=secret",
            "/github/callback",
        ),
        ("/invite?%74oken=secret#access_token=secret", "/invite"),
        ("/tasks?filter=access%5Ftoken%3Dsecret", "/tasks"),
        (
            "/tasks/active?redirect=/login?token=secret&accessToken=secret&fork=f",
            "/tasks/active?fork=f",
        ),
        (
            "/workspaces/w/tasks/new?fork=f&token=secret&tab=x#key=secret",
            "/workspaces/w/tasks/new?fork=f&tab=x",
        ),
    ] {
        assert_eq!(
            web_url(&api, path),
            format!("https://private.example:8443/apps/rq{suffix}")
        );
    }
}

#[gpui::test]
fn both_commands_use_the_current_session_and_route(cx: &mut gpui::TestAppContext) {
    use system::Command::{CopyUrl, OpenInBrowser};
    let app = cx.new(|_| Desktop::new("/workspaces/a?token=secret".into(), false, false));
    app.update(cx, |d, cx| {
        d.page_command(CopyUrl, cx);
        assert!(d.toast.is_none());
        cx.set_global(terminal::SessionClient(
            client::api::Api::new("https://one.example").unwrap(),
        ));
        d.page_command(CopyUrl, cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("https://one.example/workspaces/a")
        );
        d.visit("/tasks/active?filter=mine".into());
        cx.set_global(terminal::SessionClient(
            client::api::Api::new("https://two.example/rq").unwrap(),
        ));
        d.page_command(OpenInBrowser, cx);
    });
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://two.example/rq/tasks/active?filter=mine")
    );
}
