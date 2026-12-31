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
        "../../../../tauri/src-tauri/icons/32x32.png"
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
fn menu(items: &[TrayMenuItem]) -> Menu {
    let menu = Menu::new();
    for item in items {
        match item {
            TrayMenuItem::Separator => {
                let _ = menu.append(&PredefinedMenuItem::separator());
            }
            TrayMenuItem::Item {
                id, label, enabled, ..
            } => {
                let _ = menu.append(&MenuItem::with_id(id, label, *enabled, None));
            }
        }
    }
    menu
}
pub struct Tray {
    icon: TrayIcon,
    items: Vec<TrayMenuItem>,
    new_task: String,
}
impl Tray {
    pub fn new() -> Option<Self> {
        let items = tray::build_tray_menu_template(&[], 0);
        let icon = TrayIconBuilder::new()
            .with_icon(icon(false)?)
            .with_menu(Box::new(menu(&items)))
            .with_tooltip(tray::tray_tooltip(0))
            .build()
            .ok()?;
        Some(Self {
            icon,
            items,
            new_task: "/".into(),
        })
    }
    pub fn update(&mut self, workspaces: &[RecentWorkspace], count: i64) {
        self.new_task = tray::new_task_route(workspaces);
        self.items = tray::build_tray_menu_template(workspaces, count);
        self.icon.set_menu(Some(Box::new(menu(&self.items))));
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
    pub fn poll(&self, events: &Events) {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if let Some(action) = tray::action_for_id(&self.items, event.id.as_ref()) {
                events.send(match action {
                    TrayAction::Open => Event::Reopen,
                    TrayAction::NewTask => Event::Navigate(self.new_task.clone()),
                    TrayAction::OpenWorkspace(id) => Event::Navigate(format!("/workspaces/{id}")),
                    TrayAction::Quit => Event::Menu(Command::Action(ActionId::Quit)),
                })
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                events.reopen()
            }
        }
    }
}
#[test]
fn icons() {
    assert!(icon(false).is_some());
    assert!(icon(true).is_some());
}
