// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{ActionId, Command, Event, Events, RecentWorkspace};
use agentrq_desktop_core::{
    notifications::badge_for,
    tray::{self, TrayAction, TrayMenuItem},
};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

fn icon(unread: bool) -> Option<Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!(
        "../../../bundle/icons/32x32.png"
    )));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut bytes = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut bytes).ok()?;
    if unread {
        for y in 0..12i32 {
            for x in 20..32i32 {
                if (x - 26).pow(2) + (y - 6).pow(2) <= 32 {
                    let start = (y * 32 + x) as usize * 4;
                    bytes
                        .get_mut(start..start + 4)?
                        .copy_from_slice(&[240, 48, 68, 255]);
                }
            }
        }
    }
    Icon::from_rgba(bytes, info.width, info.height).ok()
}
fn template(workspaces: &[RecentWorkspace], count: i64) -> Vec<TrayMenuItem> {
    let mut items = tray::build_tray_menu_template(workspaces, count);
    for item in &mut items {
        if let TrayMenuItem::Item {
            label,
            action: Some(action),
            ..
        } = item
        {
            match action {
                TrayAction::Open => *label = format!("Open {}", super::PRODUCT),
                TrayAction::Quit => *label = format!("Quit {}", super::PRODUCT),
                _ => {}
            }
        }
    }
    items
}

#[test]
fn tray_uses_the_same_product_as_the_application_menu() {
    let items = template(&[], 0);
    for (id, verb) in [("open", "Open"), ("quit", "Quit")] {
        assert_eq!(
            tray::find_menu_items(&items, id)[0].text().unwrap(),
            format!("{verb} {}", super::PRODUCT)
        );
    }
}

fn menu(items: &[TrayMenuItem]) -> Menu {
    let menu = Menu::new();
    for item in items {
        let result = match item {
            TrayMenuItem::Separator => menu.append(&PredefinedMenuItem::separator()),
            TrayMenuItem::Item {
                id, label, enabled, ..
            } => menu.append(&MenuItem::with_id(id, label, *enabled, None)),
        };
        if result.is_err() {
            eprintln!("[tray] could not append menu item");
        }
    }
    menu
}
/// The workspaces the tray offers: those that raised a notification first,
/// then the sidebar's order.
#[derive(Default)]
pub(crate) struct Recents {
    known: Vec<RecentWorkspace>,
    used: Vec<String>,
}
impl Recents {
    /// The signed-in profile's workspaces. None means nobody is signed in.
    pub fn set(&mut self, known: Vec<RecentWorkspace>) {
        self.used.retain(|id| known.iter().any(|w| &w.id == id));
        self.known = known;
    }
    /// A notification names its workspace in the page it opens.
    pub fn touch(&mut self, route: &str) {
        let Some(id) = route
            .strip_prefix("/workspaces/")
            .and_then(|rest| rest.split('/').next())
            .filter(|id| !id.is_empty())
        else {
            return;
        };
        self.used.retain(|other| other != id);
        self.used.insert(0, id.into());
    }
    pub fn list(&self) -> Vec<RecentWorkspace> {
        let used = self
            .used
            .iter()
            .filter_map(|id| self.known.iter().find(|w| &w.id == id));
        let rest = self.known.iter().filter(|w| !self.used.contains(&w.id));
        used.chain(rest)
            .take(tray::MAX_RECENT_WORKSPACES)
            .cloned()
            .collect()
    }
}

/// System tray icon and menu owned by the desktop event listener.
pub struct Tray {
    icon: TrayIcon,
    events: Events,
}
impl Tray {
    /// Create the icon when a tray is available.
    pub fn new(events: Events) -> Option<Self> {
        let items = template(&[], 0);
        let icon = TrayIconBuilder::new()
            .with_icon(icon(false)?)
            .with_menu(Box::new(menu(&items)))
            .with_tooltip(tray::tray_tooltip(0))
            // A left click opens the window, below.
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                clicks.reopen()
            }
        }));
        Some(Self { icon, events })
    }
    /// Refresh workspace shortcuts, tooltip and unread badge.
    pub fn update(&mut self, workspaces: &[RecentWorkspace], count: i64) {
        let new_task = tray::new_task_route(workspaces);
        let items = template(workspaces, count);
        self.icon.set_menu(Some(Box::new(menu(&items))));
        let events = self.events.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
            if let Some(action) = tray::action_for_id(&items, event.id.as_ref()) {
                events.send(tray_event(action, &new_task));
            }
        })));
        // A disappearing tray may reject these cosmetic updates. The next
        // refresh always reapplies both, independently.
        let _ = self.icon.set_tooltip(Some(tray::tray_tooltip(count)));
        let badge = badge_for(count, if cfg!(windows) { "win32" } else { "darwin" });
        let _ = self
            .icon
            .set_icon(icon(badge.overlay.is_some() || !badge.badge.is_empty()));
        #[cfg(target_os = "macos")]
        if let Some(main) = objc2::MainThreadMarker::new() {
            let tile = objc2_app_kit::NSApplication::sharedApplication(main).dockTile();
            tile.setBadgeLabel(Some(&objc2_foundation::NSString::from_str(&badge.badge)));
        }
    }
}

fn tray_event(action: TrayAction, new_task: &str) -> Event {
    match action {
        TrayAction::Open => Event::Reopen,
        TrayAction::NewTask => Event::Navigate(new_task.into()),
        TrayAction::OpenWorkspace(id) => Event::Navigate(format!("/workspaces/{id}")),
        TrayAction::Quit => Event::Menu(Command::Action(ActionId::Quit)),
    }
}

#[test]
fn tray_routes() {
    assert_eq!(tray_event(TrayAction::Open, "/"), Event::Reopen);
    assert_eq!(
        tray_event(TrayAction::NewTask, "/new"),
        Event::Navigate("/new".into())
    );
    assert_eq!(
        tray_event(TrayAction::OpenWorkspace("work".into()), "/"),
        Event::Navigate("/workspaces/work".into())
    );
    assert_eq!(
        tray_event(TrayAction::Quit, "/"),
        Event::Menu(Command::Action(ActionId::Quit))
    );
}
#[test]
fn recent_workspaces_follow_notifications_and_the_signed_in_profile() {
    let space = |id: &str| RecentWorkspace {
        id: id.into(),
        name: id.to_uppercase(),
    };
    let ids = |r: &Recents| r.list().into_iter().map(|w| w.id).collect::<Vec<_>>();
    let mut recents = Recents::default();
    assert!(recents.list().is_empty());
    recents.set(["a", "b", "c", "d", "e", "f"].map(space).into());
    assert_eq!(ids(&recents), ["a", "b", "c", "d", "e"]);
    recents.touch("/workspaces/f/tasks/t1");
    recents.touch("/workspaces/c/tasks/t2");
    recents.touch("/workspaces/f/tasks/t3");
    for other in ["/", "/workspaces/", "/tasks/active"] {
        recents.touch(other);
    }
    assert_eq!(ids(&recents), ["f", "c", "a", "b", "d"]);
    // A deleted workspace goes, and another profile starts afresh.
    recents.set(["a", "c"].map(space).into());
    assert_eq!(ids(&recents), ["c", "a"]);
    recents.set(vec![]);
    recents.set(["a", "c"].map(space).into());
    assert_eq!(ids(&recents), ["a", "c"]);
}
#[test]
fn icons() {
    assert!(icon(false).is_some());
    assert!(icon(true).is_some());
}
