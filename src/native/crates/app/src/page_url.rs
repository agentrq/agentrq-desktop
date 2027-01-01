// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

// The two page actions in WindowMenu.vue have no dedicated shortcut.
pub(super) fn icon_for(command: system::Command) -> Option<&'static str> {
    match command {
        system::Command::CopyUrl => Some(
            r#"<path stroke-width="1.75" d="M13.19 8.688a4.5 4.5 0 011.242 7.244l-4.5 4.5a4.5 4.5 0 01-6.364-6.364l1.757-1.757m13.35-.622l1.757-1.757a4.5 4.5 0 00-6.364-6.364l-4.5 4.5a4.5 4.5 0 001.242 7.244" />"#,
        ),
        system::Command::OpenInBrowser => Some(
            r#"<path stroke-width="1.75" d="M13.5 6H5.25A2.25 2.25 0 003 8.25v10.5A2.25 2.25 0 005.25 21h10.5A2.25 2.25 0 0018 18.75V10.5m-10.5 6L21 3m0 0h-5.25M21 3v5.25" />"#,
        ),
        _ => None,
    }
}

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
        let url = if let Some(session) = cx.try_global::<terminal::SessionClient>() {
            web_url(&session.0, &self.path)
        } else if let Ok(api) = client::api::Api::new(self.profile_server()) {
            web_url(&api, &self.path)
        } else {
            return;
        };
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
    assert!(icon_for(CopyUrl).is_some());
    assert!(icon_for(OpenInBrowser).is_some());
    assert_ne!(icon_for(CopyUrl), icon_for(OpenInBrowser));
    assert!(icon_for(system::Command::Print).is_none());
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
