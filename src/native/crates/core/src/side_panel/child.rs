// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The side panel's guest as a native child webview (the Tauri shell).
//!
//! Electron's guest is a `<webview>` element; Tauri's is a webview of its own,
//! laid over the main one. What that changes is decided here: the label that
//! tells a guest from the app, where its storage lives, where it is placed,
//! what a frame may load, which clicks mean "in my browser".

use serde::Serialize;
#[cfg(test)]
use serde_json::json;
use url::Url;

use crate::profiles::data_store_id;

/// Every guest's label starts with this, and nothing else's does. The main
/// capability names the `main` webview only, so a guest gets no command.
pub const GUEST_LABEL_PREFIX: &str = "panel-guest-";

/// The label of the `n`th guest this run.
pub fn guest_label(n: u32) -> String {
    format!("{GUEST_LABEL_PREFIX}{n}")
}

/// The number in a guest's label, which the side panel's rules know it by;
/// `None` for any webview that is not a side panel guest.
pub fn guest_number(label: &str) -> Option<u32> {
    label
        .strip_prefix(GUEST_LABEL_PREFIX)
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse().ok())
}

pub fn is_guest_label(label: &str) -> bool {
    guest_number(label).is_some()
}

/// The name of the folder (or, on macOS, the store) a profile's guests keep
/// their cookies and storage in. Never the profile's own, so no guest ever
/// carries `at`.
pub fn panel_data_dir(profile_id: &str) -> String {
    format!("panel-{profile_id}")
}

/// Where a guest keeps its browsing on macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestStore {
    /// The profile's panel store, from macOS 14, where WKWebView has them.
    Named([u8; 16]),
    /// A store that is never written to disk. wry gives the default store,
    /// the app's own, to a named one before macOS 14.
    Ephemeral,
}

/// The store of `profile_id`'s guests on macOS `major`.
pub fn guest_store(profile_id: &str, major: isize) -> GuestStore {
    if major >= 14 {
        GuestStore::Named(data_store_id(&panel_data_dir(profile_id)))
    } else {
        GuestStore::Ephemeral
    }
}

/// The host element's box, in CSS pixels, as the page measured it.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct HostRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where the guest goes, in the window's logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The guest's place for a host measured at `rect` in a page zoomed to
/// `zoom`: a CSS pixel is `zoom` logical pixels. `None` when the page sent
/// something that is not a box.
pub fn place(rect: HostRect, zoom: f64) -> Option<Placement> {
    let values = [rect.x, rect.y, rect.width, rect.height];
    if !values.iter().all(|v| v.is_finite()) {
        return None;
    }
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    };
    Some(Placement {
        x: rect.x * zoom,
        y: rect.y * zoom,
        width: rect.width.max(0.0) * zoom,
        height: rect.height.max(0.0) * zoom,
    })
}

/// What was held down when a guest asked for a new window.
#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    pub control: bool,
    pub meta: bool,
    /// The middle mouse button.
    pub middle: bool,
}

/// Chromium's disposition for a new-window request, which wry does not
/// report: a Cmd-click on macOS, a Ctrl-click elsewhere, or a middle click is
/// `background-tab`, somebody asking for the page in their browser. Anything
/// else is `""`. `platform` is `process.platform`'s name for it.
pub fn disposition(held: Modifiers, platform: &str) -> &'static str {
    let link_key = if platform == "darwin" {
        held.meta
    } else {
        held.control
    };
    if link_key || held.middle {
        "background-tab"
    } else {
        ""
    }
}

/// What the webview said about a navigation, for [`link_click`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NavigationKind {
    /// Somebody followed a link: not a script, a form, a reload or a frame
    /// loading its own document.
    pub link_clicked: bool,
    /// The click was the person's own, not one a script made.
    pub user_gesture: bool,
    /// What the click itself held down, never the keys held now.
    pub held: Modifiers,
}

/// The modifiers of a person's own click on a link, or `None` for every other
/// navigation, which no key held at the time may send to the browser.
pub fn link_click(kind: NavigationKind) -> Option<Modifiers> {
    (kind.link_clicked && kind.user_gesture).then_some(kind.held)
}

/// Whether a navigation is a Cmd/Ctrl-click on a link, to be taken to the
/// browser as Chromium's `background-tab` would be. WebKit does not turn that
/// click into a new-window request, and wry reports no modifiers, so the
/// platform reads the click itself ([`link_click`]); WebView2 asks for a
/// window, so it never comes here.
pub fn opens_elsewhere(
    url: &str,
    click: Option<Modifiers>,
    platform: &str,
    webview2: bool,
) -> bool {
    let Some(held) = click else {
        return false;
    };
    !webview2
        && disposition(held, platform) == "background-tab"
        && (url.starts_with("http:") || url.starts_with("https:"))
}

/// Whether a guest is asked to load the app's own assets or IPC, which Tauri
/// serves on every webview: `tauri://localhost` and `ipc://localhost`, which
/// WebView2 spells `http://tauri.localhost` and `http://ipc.localhost`.
pub fn is_app_internal(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    matches!(url.scheme(), "tauri" | "ipc")
        || matches!(url.host_str(), Some("tauri.localhost" | "ipc.localhost"))
}

/// Whether a navigation the shell cannot place in a frame is a subframe's own
/// document. WebKitGTK asks about every frame's navigation, and an
/// `<iframe srcdoc>` is `about:srcdoc`, which no top-level page can be; it is
/// let through rather than blocking every editor and embed that uses one.
pub fn is_srcdoc(url: &str) -> bool {
    url == "about:srcdoc"
}

/// Fill in the platform and whether the webview can never show a site's
/// notification (WKWebView).
pub fn guest_init_script(source: &str, webview2: bool, no_notifications: bool) -> String {
    let literal = |value: bool| if value { "true" } else { "false" };
    source
        .replace("__WEBVIEW2__", literal(webview2))
        .replace("__NO_NOTIFICATIONS__", literal(no_notifications))
}

/// What a guest's init script tells WebView2's shell when its page left a
/// key unhandled: this, and the key as `KeyboardEvent.key` spells it.
pub const KEY_MESSAGE: &str = "agentrq-panel-key:";

/// The key in a guest's message, or `None` for any other message.
pub fn reported_key(message: &str) -> Option<&str> {
    message.strip_prefix(KEY_MESSAGE)
}

/// What the main window hears about a guest.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum GuestEvent {
    /// It started or stopped loading.
    Loading {
        label: String,
        loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    /// Its address changed; `in_page` when no document was loaded for it.
    Navigate {
        label: String,
        url: String,
        in_page: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    /// A document could not be loaded.
    Fail {
        label: String,
        code: i64,
        description: String,
    },
    /// It took the keyboard, so the page's own focused element no longer has it.
    Focus { label: String },
    /// Find in page counted its matches: Electron's `found-in-page`.
    Found {
        label: String,
        active: u32,
        total: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_label_is_the_prefix_and_a_number() {
        assert_eq!(guest_label(7), "panel-guest-7");
        assert!(is_guest_label(&guest_label(0)));
        assert_eq!(guest_number(&guest_label(u32::MAX)), Some(u32::MAX));
        for label in [
            "main",
            "panel-guest-",
            "panel-guest-x",
            "panel-guest-1a",
            "panel-guest-+1",
            "panel-guest-99999999999",
            "xpanel-guest-1",
            "sign-in",
        ] {
            assert!(!is_guest_label(label), "{label}");
        }
    }

    #[test]
    fn the_data_dir_is_the_panels_never_the_profiles() {
        assert_eq!(panel_data_dir("p1"), "panel-p1");
        assert_ne!(panel_data_dir("p1"), "p1");
    }

    #[test]
    fn place_scales_css_pixels_by_the_zoom() {
        let rect = HostRect {
            x: 10.0,
            y: 20.0,
            width: 300.0,
            height: 400.0,
        };
        assert_eq!(
            place(rect, 1.25),
            Some(Placement {
                x: 12.5,
                y: 25.0,
                width: 375.0,
                height: 500.0,
            })
        );
        // A zoom that is not one counts as 100%.
        for zoom in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(place(rect, zoom).map(|p| p.width), Some(300.0), "{zoom}");
        }
    }

    #[test]
    fn place_refuses_what_is_not_a_box_and_never_goes_negative() {
        let rect = HostRect {
            x: f64::NAN,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        assert_eq!(place(rect, 1.0), None);
        let collapsed = HostRect {
            x: -5.0,
            y: 0.0,
            width: -1.0,
            height: -2.0,
        };
        assert_eq!(
            place(collapsed, 1.0),
            Some(Placement {
                x: -5.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            })
        );
    }

    #[test]
    fn the_link_key_and_the_middle_button_mean_the_browser() {
        let control = Modifiers {
            control: true,
            ..Default::default()
        };
        let meta = Modifiers {
            meta: true,
            ..Default::default()
        };
        let middle = Modifiers {
            middle: true,
            ..Default::default()
        };
        assert_eq!(disposition(control, "linux"), "background-tab");
        assert_eq!(disposition(control, "win32"), "background-tab");
        assert_eq!(disposition(control, "darwin"), "");
        assert_eq!(disposition(meta, "darwin"), "background-tab");
        assert_eq!(disposition(meta, "linux"), "");
        assert_eq!(disposition(middle, "darwin"), "background-tab");
        assert_eq!(disposition(Modifiers::default(), "linux"), "");
    }

    #[test]
    fn only_srcdoc_is_a_frames_own_document() {
        assert!(is_srcdoc("about:srcdoc"));
        assert!(!is_srcdoc("about:blank"));
        assert!(!is_srcdoc("about:srcdoc#x"));
    }

    #[test]
    fn the_init_script_learns_the_platforms_form() {
        assert_eq!(
            guest_init_script("__NO_NOTIFICATIONS__", false, true),
            "true"
        );
        assert_eq!(
            guest_init_script("__NO_NOTIFICATIONS__", false, false),
            "false"
        );
    }

    #[test]
    fn a_link_key_on_webkit_takes_a_web_page_to_the_browser() {
        let ctrl = Some(Modifiers {
            control: true,
            ..Modifiers::default()
        });
        let page = "https://a.example/";
        assert!(opens_elsewhere(page, ctrl, "linux", false));
        assert!(opens_elsewhere("http://a.example/", ctrl, "linux", false));
        // Not a click, not held, not the link key there, not WebView2, not
        // the web.
        assert!(!opens_elsewhere(page, None, "linux", false));
        assert!(!opens_elsewhere(
            page,
            Some(Modifiers::default()),
            "linux",
            false
        ));
        assert!(!opens_elsewhere(page, ctrl, "darwin", false));
        assert!(!opens_elsewhere(page, ctrl, "win32", true));
        assert!(!opens_elsewhere("about:blank", ctrl, "linux", false));
    }

    #[test]
    fn only_a_persons_own_link_click_carries_its_keys() {
        let held = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let click = NavigationKind {
            link_clicked: true,
            user_gesture: true,
            held,
        };
        assert_eq!(link_click(click).map(|m| m.control), Some(true));
        // A script's location change or click(), a form, a frame's own load.
        for kind in [
            NavigationKind {
                user_gesture: false,
                ..click
            },
            NavigationKind {
                link_clicked: false,
                ..click
            },
            NavigationKind::default(),
        ] {
            assert!(link_click(kind).is_none());
            assert!(!opens_elsewhere(
                "https://a.example/",
                link_click(kind),
                "linux",
                false
            ));
        }
    }

    #[test]
    fn each_profiles_guests_keep_a_store_of_their_own() {
        assert_eq!(
            guest_store("p1", 14),
            GuestStore::Named(data_store_id("panel-p1"))
        );
        assert_ne!(
            guest_store("p1", 14),
            GuestStore::Named(data_store_id("p1")),
            "never the profile's own"
        );
        assert_eq!(
            guest_store("p2", 26),
            GuestStore::Named(data_store_id("panel-p2"))
        );
        // Before macOS 14 wry would hand out the default store, the app's.
        assert_eq!(guest_store("p1", 13), GuestStore::Ephemeral);
        assert_eq!(guest_store("p1", 0), GuestStore::Ephemeral);
    }

    #[test]
    fn the_apps_own_assets_and_ipc_are_never_a_guests() {
        for url in [
            "tauri://localhost/",
            "tauri://localhost/assets/index.js",
            "ipc://localhost/side_panel_guest_open",
            "http://tauri.localhost/",
            "https://tauri.localhost/index.html",
            "http://ipc.localhost/x",
        ] {
            assert!(is_app_internal(url), "{url}");
        }
        for url in [
            "https://a.example/",
            "https://tauri.localhost.example/",
            "https://notes.example/",
            "about:blank",
            "not a url",
        ] {
            assert!(!is_app_internal(url), "{url}");
        }
    }

    #[test]
    fn a_key_message_names_the_key() {
        assert_eq!(reported_key("agentrq-panel-key:r"), Some("r"));
        assert_eq!(reported_key("agentrq-panel-key:"), Some(""));
        assert_eq!(reported_key("{\"cmd\":\"x\"}"), None);
    }

    #[test]
    fn events_cross_in_camel_case() {
        let event = GuestEvent::Navigate {
            label: "panel-guest-1".to_string(),
            url: "https://a.example/".to_string(),
            in_page: true,
            can_go_back: true,
            can_go_forward: false,
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({"kind": "navigate", "label": "panel-guest-1", "url": "https://a.example/", "inPage": true, "canGoBack": true, "canGoForward": false})
        );
        let loading = GuestEvent::Loading {
            label: "l".to_string(),
            loading: true,
            can_go_back: false,
            can_go_forward: false,
        };
        assert_eq!(serde_json::to_value(&loading).unwrap()["kind"], "loading");
        let fail = GuestEvent::Fail {
            label: "l".to_string(),
            code: -2,
            description: "x".to_string(),
        };
        assert_eq!(serde_json::to_value(&fail).unwrap()["code"], -2);
        let focus = GuestEvent::Focus {
            label: "l".to_string(),
        };
        assert_eq!(
            serde_json::to_value(&focus).unwrap(),
            json!({"kind": "focus", "label": "l"})
        );
        let found = GuestEvent::Found {
            label: "l".to_string(),
            active: 1,
            total: 3,
        };
        assert_eq!(
            serde_json::to_value(&found).unwrap(),
            json!({"kind": "found", "label": "l", "active": 1, "total": 3})
        );
    }
}
