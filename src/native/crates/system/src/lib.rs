// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Desktop services. All UI work, including tray creation, stays on the main thread.
mod instance;
mod links;
#[cfg(target_os = "macos")]
mod macos;
mod menus;
mod panic_log;
mod printing;
pub use panic_log::{
    existing_crash_log, install as install_panic_log, route as panic_route,
    take_notice as take_crash_notice,
};
#[cfg(any(windows, test))]
mod coverage;
#[cfg(target_os = "linux")]
pub mod graphics;
mod tray;
pub mod updates;
mod window;
pub use agentrq_desktop_core::menu::{MenuItem, Submenu};
pub use agentrq_desktop_core::{
    app_icon,
    menu::{ActionId, Role},
    notifications,
    tray::RecentWorkspace,
};
use agentrq_desktop_core::{
    deep_link,
    notifications::{Notification, NotificationGate, SystemClock},
};
#[cfg(windows)]
pub use coverage::observe_coverage;
pub use instance::primary;
pub use links::register_links;
pub use menus::{Command, commands, install, menu_groups, set_menus};
use std::path::PathBuf;
pub use tray::Tray;
pub use window::*;

/// An OS or application event for the owning desktop window.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Deliver a notification if its tag has not already been shown.
    Notification(Notification),
    /// Remove delivered task titles before the next person signs in.
    SignedOut,
    /// Bring the existing window forward.
    Reopen,
    /// Activate the window and visit an internal route.
    Navigate(String),
    /// Execute a menu or keyboard action.
    Menu(Command),
    /// Notification tag and route to deduplicate before navigation.
    Clicked(String, String),
    /// The person looked at the window, which answers every notification.
    Seen,
    /// The signed-in profile's workspaces, for the tray.
    Workspaces(Vec<RecentWorkspace>),
}
/// Send desktop events from platform callbacks or background workers.
#[derive(Clone)]
pub struct Events(async_channel::Sender<Event>);
/// Window-owned queue and notification click history.
pub struct Inbox {
    receiver: async_channel::Receiver<Event>,
    clicked: NotificationGate<SystemClock>,
}
/// Create the desktop event queue before registering platform callbacks.
pub fn channel() -> (Events, Inbox) {
    let (tx, receiver) = async_channel::unbounded();
    (
        Events(tx),
        Inbox {
            receiver,
            clicked: NotificationGate::new(SystemClock),
        },
    )
}
impl Inbox {
    #[cfg(test)]
    fn drain(&mut self) -> impl Iterator<Item = Event> + '_ {
        let receiver = self.receiver.clone();
        std::iter::from_fn(move || receiver.try_recv().ok()).filter_map(|item| self.accept(item))
    }
    fn accept(&mut self, item: Event) -> Option<Event> {
        match item {
            Event::Clicked(id, route) => self.clicked.allow(&id).then_some(Event::Navigate(route)),
            e => Some(e),
        }
    }
}
/// Display name for this build.
pub const PRODUCT: &str = if cfg!(feature = "preview") {
    "AgentRQ Preview"
} else {
    "AgentRQ"
};
/// Installed executable name for this build.
pub const BINARY: &str = if cfg!(feature = "preview") {
    "agentrq-preview"
} else {
    "agentrq-tauri"
};

/// Isolate Preview automation from both installed profiles and normal Preview data.
pub fn smoke_directory() -> Option<PathBuf> {
    if cfg!(feature = "preview") {
        std::env::var_os("AGENTRQ_PREVIEW_SMOKE_DIR").map(PathBuf::from)
    } else {
        None
    }
}

/// Locate this build’s private profile and window state.
///
/// # Errors
/// Fails when no local data directory is available.
pub fn directory() -> std::io::Result<PathBuf> {
    if let Some(dir) = smoke_directory() {
        return Ok(dir);
    }
    dirs::data_local_dir()
        .map(|dir| {
            dir.join(if cfg!(feature = "preview") {
                BINARY
            } else {
                "agentrq-native"
            })
        })
        .ok_or_else(|| std::io::Error::other("no local data directory"))
}
/// Tauri's app_data_dir uses roaming data on Windows. Keep it read-only.
pub fn installed_profiles() -> Option<PathBuf> {
    if smoke_directory().is_some() {
        return None;
    }
    let id = "com.agentrq.desktop.tauri";
    dirs::data_dir().map(|dir| {
        dir.join(id)
            .join(agentrq_desktop_core::server_config::CONFIG_FILENAME)
    })
}

#[test]
fn installed_profile_location_matches_bundle() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../../bundle/tauri.conf.json")).unwrap();
    let root = directory().unwrap();
    if cfg!(feature = "preview") {
        assert_eq!(PRODUCT, "AgentRQ Preview");
        assert_eq!(root.file_name().unwrap(), "agentrq-preview");
        assert_ne!(BINARY, config["mainBinaryName"]);
        assert!(!updates::Settings::default().enabled);
    } else {
        assert_eq!(root.file_name().unwrap(), "agentrq-native");
        assert_eq!(BINARY, config["mainBinaryName"]);
        assert_eq!(PRODUCT, config["productName"]);
    }
    let file = installed_profiles().unwrap();
    assert_eq!(file.file_name().unwrap(), "agentrq-desktop.json");
    assert_eq!(
        file.parent().unwrap().file_name().unwrap(),
        config["identifier"].as_str().unwrap()
    );
}

/// Parse a supported deep link into an internal route.
pub fn route(url: &str) -> Option<String> {
    deep_link::parse_deep_link(url, deep_link::DEEP_LINK_SCHEME)
        .or_else(|| deep_link::parse_deep_link(url, deep_link::DEEP_LINK_SCHEME_TAURI))
}
/// Whether an argument is one of the app's links, known or not.
pub fn is_link(arg: &str) -> bool {
    [
        deep_link::DEEP_LINK_SCHEME,
        deep_link::DEEP_LINK_SCHEME_TAURI,
    ]
    .iter()
    .any(|scheme| {
        arg.strip_prefix(scheme)
            .is_some_and(|rest| rest.starts_with(':'))
    })
}
impl Events {
    /// Queue an event while its window is alive.
    pub fn send(&self, event: Event) {
        // Late platform callbacks can only fail when the window inbox has closed.
        let _ = self.0.try_send(event);
    }
    /// Ask the owning window to come forward.
    pub fn reopen(&self) {
        self.send(Event::Reopen)
    }
    /// Queue navigation for a recognized deep link.
    pub fn open(&self, url: &str) {
        if let Some(path) = route(url) {
            self.send(Event::Navigate(path))
        }
    }
    /// Register URL and reopen callbacks before starting the application.
    pub fn attach(&self, app: &gpui::Application) {
        let urls = self.clone();
        let reopen = self.clone();
        app.on_open_urls(move |links| {
            for link in links {
                urls.open(&link)
            }
        })
        .on_reopen(move |_| reopen.reopen());
    }
    #[cfg(target_os = "macos")]
    fn watch_clicks(&self, cx: &gpui::App) {
        let events = self.clone();
        cx.on_system_notification_response(move |click, _| {
            if let Ok((tag, path)) = serde_json::from_str(&click.tag) {
                events.send(Event::Clicked(tag, path))
            }
        });
    }
    /// On a Mac the notification's identity carries its route, so a click opens
    /// it even in an app the click itself started.
    fn notify(
        &self,
        n: Notification,
        cx: &gpui::App,
        #[cfg(not(target_os = "macos"))] ended: async_channel::Receiver<()>,
    ) {
        #[cfg(target_os = "macos")]
        cx.show_system_notification(gpui::SystemNotification {
            tag: serde_json::json!([n.tag, n.route]).to_string().into(),
            title: n.title.into(),
            body: n.body.into(),
            actions: vec![],
        });
        #[cfg(not(target_os = "macos"))]
        {
            let _ = cx;
            let events = self.clone();
            std::thread::spawn(move || {
                if ended.is_closed() {
                    return;
                }
                let mut builder = notify_rust::Notification::new();
                #[cfg(windows)]
                builder.app_id(TOAST_APP);
                builder.appname(PRODUCT).summary(&n.title).body(&n.body);
                #[cfg(target_os = "linux")]
                builder.action("default", "Open");
                let Ok(handle) = builder.show() else {
                    // Notification errors may include text from the task.
                    eprintln!("[notifications] could not show desktop notification");
                    return;
                };
                #[cfg(target_os = "linux")]
                pollster::block_on(async {
                    let action = handle.wait_for_action_async(|response| {
                        if response.is_default_action() && !ended.is_closed() {
                            events.send(Event::Clicked(n.tag, n.route))
                        }
                    });
                    if signed_out_first(&ended, action).await {
                        handle.close_async().await;
                    }
                });
                #[cfg(windows)]
                if ended.is_closed() {
                    clear_toasts();
                    return;
                }
                #[cfg(windows)]
                // A dismissed toast has no action to dispatch.
                let _ = handle.wait_for_response(
                    move |response: &notify_rust::NotificationResponse| {
                        if response.is_default_action() && !ended.is_closed() {
                            events.send(Event::Clicked(n.tag, n.route))
                        }
                    },
                );
            });
        }
    }
}
// Closing the session channel wakes every waiter. Keep the original D-Bus
// handle alive for CloseNotification, even if sign-out raced with show().
#[cfg(target_os = "linux")]
async fn signed_out_first(
    ended: &async_channel::Receiver<()>,
    action: impl Future<Output = ()>,
) -> bool {
    let mut closed = std::pin::pin!(ended.recv());
    let mut action = std::pin::pin!(action);
    std::future::poll_fn(|cx| {
        if closed.as_mut().poll(cx).is_ready() {
            return std::task::Poll::Ready(true);
        }
        action.as_mut().poll(cx).map(|()| false)
    })
    .await
}

#[cfg(target_os = "linux")]
#[test]
fn sign_out_closes_every_live_notification_but_not_the_next_session() {
    let (tx, rx) = async_channel::bounded(1);
    assert!(!pollster::block_on(signed_out_first(&rx, async {})));
    let second = rx.clone();
    tx.close();
    for handle in [rx, second] {
        assert!(pollster::block_on(signed_out_first(
            &handle,
            std::future::pending()
        )));
    }
    let (_tx, next) = async_channel::bounded(1);
    assert!(!pollster::block_on(signed_out_first(&next, async {})));
}

// Use the installed app's identity for both delivery and removal. The
// notification library's default identity is shared with unrelated apps.
#[cfg(windows)]
const TOAST_APP: &str = if cfg!(feature = "preview") {
    "com.agentrq.desktop.preview"
} else {
    "com.agentrq.desktop.tauri"
};

#[cfg(windows)]
fn clear_toasts() {
    use std::os::windows::process::CommandExt;
    let Some(root) = std::env::var_os("SystemRoot") else {
        return;
    };
    let _ = std::process::Command::new(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile","-NonInteractive","-Command",
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime]::History.Clear($env:AGENTRQ_TOAST_APP)"])
        .env("AGENTRQ_TOAST_APP", TOAST_APP)
        .creation_flags(0x0800_0000)
        .status();
}

/// The click reaches a fresh process too, which never posted the notification.
#[cfg(target_os = "macos")]
#[gpui::test]
fn a_clicked_notification_opens_its_task(cx: &mut gpui::TestAppContext) {
    let (events, mut inbox) = channel();
    cx.update(|cx| {
        cx.set_app_identity("com.agentrq.desktop.preview", PRODUCT);
        events.watch_clicks(cx);
        events.notify(
            Notification {
                title: "Reply".into(),
                body: "Done".into(),
                route: "/workspaces/w/tasks/t".into(),
                tag: "t:m".into(),
            },
            cx,
        );
    });
    let shown = cx.shown_system_notifications().remove(0);
    assert_eq!((&*shown.title, &*shown.body), ("Reply", "Done"));
    for tag in [shown.tag, "not one of the app's".into()] {
        cx.simulate_system_notification_response(gpui::SystemNotificationResponse {
            tag,
            action_id: None,
        });
    }
    assert_eq!(
        inbox.drain().collect::<Vec<_>>(),
        [Event::Navigate("/workspaces/w/tasks/t".into())]
    );
}
#[test]
fn a_link_is_told_from_an_option() {
    for link in [
        "agentrq://tasks/a",
        "agentrq-tauri://nowhere",
        "agentrq-tauri:",
    ] {
        assert!(is_link(link), "{link}");
    }
    for other in ["--demo", "agentrq", "agentrqx://a", "https://agentrq.com"] {
        assert!(!is_link(other), "{other}");
    }
}
#[test]
fn cold_and_warm() {
    let (tx, mut rx) = channel();
    tx.open("agentrq://tasks/abc");
    tx.open("agentrq://unknown/abc");
    for _ in 0..2 {
        tx.send(Event::Clicked("id".into(), "/tasks/abc2".into()))
    }
    assert_eq!(
        rx.drain().collect::<Vec<_>>(),
        [
            Event::Navigate("/tasks/abc".into()),
            Event::Navigate("/tasks/abc2".into())
        ]
    );
    tx.open("agentrq-tauri://workspaces/w1");
    tx.reopen();
    assert_eq!(
        rx.drain().collect::<Vec<_>>(),
        [Event::Navigate("/workspaces/w1".into()), Event::Reopen]
    );
}

impl gpui::Global for Events {}
impl Events {
    /// Queue a server notification if it passes the profile’s filters.
    pub fn incoming(&self, event: &serde_json::Value, options: &notifications::MapOptions) {
        if let Some(notification) = notifications::map_event_to_notification(event, options) {
            self.send(Event::Notification(notification))
        }
    }
}

/// Bind the event inbox, tray and keyboard shortcut to the window’s root view.
pub fn listen<T: 'static>(
    window: &mut gpui::Window,
    cx: &mut gpui::Context<T>,
    events: Events,
    mut inbox: Inbox,
    root: PathBuf,
    recent: Vec<RecentWorkspace>,
    on_close: fn(&mut T),
    mut handler: impl FnMut(&mut T, Event, &mut gpui::Context<T>) + 'static,
) {
    use Command::*;
    updates::schedule(window, cx);
    let shortcut = menus::register_global(events.clone());
    let mut tray = Tray::new(events.clone());
    let mut count = 0;
    #[cfg(not(target_os = "macos"))]
    let mut session = async_channel::bounded::<()>(1);
    let mut delivered = NotificationGate::new(SystemClock);
    let mut recents = tray::Recents::default();
    recents.set(recent);
    let mut refresh_tray = move |recents: &tray::Recents, count| {
        if let Some(tray) = &mut tray {
            tray.update(&recents.list(), count);
        }
    };
    refresh_tray(&recents, count);
    let seen = events.clone();
    cx.observe_window_activation(window, move |_, w, _| {
        if w.is_window_active() {
            seen.send(Event::Seen)
        }
    })
    .detach();
    let state = root.clone();
    cx.observe_window_bounds(window, move |_, w, _| {
        save_window(&state, w);
    })
    .detach();
    let close = move |view: &gpui::WeakEntity<T>, cx: &mut gpui::App| {
        // If the entity has already gone, so has its recording session.
        let _ = view.update(cx, |view, cx| {
            on_close(view);
            cx.notify();
        });
    };
    let view = cx.weak_entity();
    window.on_window_should_close(cx, move |w, cx| {
        close(&view, cx);
        save_window(&root, w);
        if cfg!(target_os = "macos") {
            cx.hide();
            false
        } else {
            true
        }
    });
    let listener = cx.spawn_in(window, async move |weak, cx| {
        let _shortcut = shortcut;
        while let Ok(item) = inbox.receiver.recv().await {
            if let Some(event) = inbox.accept(item) {
                if cx
                    .update(|w, cx| match event {
                        #[cfg(target_os = "macos")]
                        Event::Menu(Standard(role)) if macos::perform(role) => {}
                        Event::Seen => {
                            if count != 0 {
                                count = 0;
                                refresh_tray(&recents, count);
                            }
                        }
                        Event::Workspaces(known) => {
                            recents.set(known);
                            refresh_tray(&recents, count);
                        }
                        Event::Menu(Action(ActionId::Quit) | Standard(Role::Quit)) => cx.quit(),
                        Event::Menu(Action(ActionId::Close) | Standard(Role::Close)) => {
                            close(&weak, cx);
                            if cfg!(target_os = "macos") {
                                cx.hide()
                            } else {
                                w.remove_window()
                            }
                        }
                        Event::Menu(Action(ActionId::Minimize) | Standard(Role::Minimize)) => {
                            w.minimize_window()
                        }
                        Event::Menu(Action(ActionId::Zoom) | Standard(Role::Zoom)) => {
                            w.zoom_window()
                        }
                        Event::Menu(Print) => printing::prompt(w),
                        Event::Menu(Action(ActionId::OpenLicences)) => menus::open_licences(w, cx),
                        Event::Menu(Action(ActionId::CheckForUpdates)) => updates::prompt(w, cx),
                        Event::Menu(Action(ActionId::ToggleFullScreen)) => w.toggle_fullscreen(),
                        Event::Menu(Standard(Role::Hide)) => {
                            close(&weak, cx);
                            cx.hide()
                        }
                        Event::Menu(Standard(Role::HideOthers)) => cx.hide_other_apps(),
                        Event::Menu(Standard(Role::Unhide)) => cx.unhide_other_apps(),
                        Event::Menu(command) if let Some(stroke) = menus::edit(command) => {
                            if let Ok(mut key) = gpui::Keystroke::parse(stroke) {
                                key.modifiers.platform = cfg!(target_os = "macos");
                                key.modifiers.control = !key.modifiers.platform;
                                w.dispatch_keystroke(key, cx);
                            }
                        }
                        Event::Menu(Action(ActionId::Delete) | Standard(Role::Delete)) => {
                            w.dispatch_keystroke(
                                gpui::Keystroke::parse("delete").expect("built-in delete key"),
                                cx,
                            );
                        }
                        Event::Menu(Standard(Role::About)) => {
                            drop(w.prompt(
                                gpui::PromptLevel::Info,
                                PRODUCT,
                                Some(env!("CARGO_PKG_VERSION")),
                                &["OK"],
                                cx,
                            ));
                        }
                        Event::SignedOut => {
                            count = 0;
                            refresh_tray(&recents, count);
                            delivered = NotificationGate::new(SystemClock);
                            inbox.clicked = NotificationGate::new(SystemClock);
                            #[cfg(not(target_os = "macos"))]
                            {
                                session.0.close();
                                session = async_channel::bounded(1);
                            }
                            #[cfg(target_os = "macos")]
                            macos::clear_notifications();
                            #[cfg(windows)]
                            std::thread::spawn(clear_toasts);
                        }
                        Event::Notification(n) => {
                            if delivered.allow(&n.tag) {
                                // Nothing is unread in a window being looked at.
                                count += i64::from(!w.is_window_active());
                                recents.touch(&n.route);
                                refresh_tray(&recents, count);
                                // macOS holds them back for the app in front.
                                if cfg!(not(target_os = "macos")) || !w.is_window_active() {
                                    events.notify(
                                        n,
                                        cx,
                                        #[cfg(not(target_os = "macos"))]
                                        session.1.clone(),
                                    )
                                }
                            }
                        }
                        other => {
                            if matches!(
                                other,
                                Event::Navigate(_)
                                    | Event::Reopen
                                    | Event::Menu(Action(ActionId::NewTask))
                            ) {
                                cx.activate(true);
                                w.activate_window();
                                count = 0;
                                refresh_tray(&recents, count);
                            }
                            let _ = weak.update(cx, |view, cx| {
                                handler(view, other, cx);
                                cx.notify()
                            });
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            if weak.upgrade().is_none() {
                break;
            }
        }
    });
    // The listener owns an Events sender itself, so an idle receive cannot
    // observe shutdown. Cancel it with the view to release the tray and hotkey.
    // Hiding a window leaves its root entity alive.
    cx.on_release(move |_, _| drop(listener)).detach();
}

#[cfg(target_os = "linux")]
#[gpui::test]
fn closing_an_idle_window_releases_its_inbox(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (events, inbox) = channel();
    let window = cx.add_window(|w, cx| {
        listen(
            w,
            cx,
            events.clone(),
            inbox,
            dir.path().into(),
            vec![],
            |_| {},
            |_, _, _| {},
        );
        gpui::Empty
    });
    cx.run_until_parked();
    assert!(!events.0.is_closed());
    window.update(cx, |_, w, _| w.remove_window()).unwrap();
    cx.run_until_parked();
    assert!(events.0.is_closed());
}

impl Events {
    /// Apply the current workspace names and mute list to a task event.
    pub fn task_event(
        &self,
        kind: &str,
        payload: &serde_json::Value,
        name: &dyn Fn(&str) -> String,
        muted: &[String],
    ) {
        if notifications::NOTIFIABLE_TYPES.contains(&kind) {
            self.incoming(
                &serde_json::json!({"type":kind,"payload":payload}),
                &notifications::MapOptions {
                    workspace_name: Some(name),
                    muted_workspaces: muted,
                },
            );
        }
    }
}
