// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{ActionId, Event, Events, Role};
use agentrq_desktop_core::{
    menu::{self, MenuOptions, Platform},
    menu_keys,
};
use gpui::{App, KeyBinding, Menu, MenuItem, OsAction};

#[derive(Debug, Clone, Copy, PartialEq, gpui::Action)]
#[action(no_json)]
pub enum Command {
    Print,
    CopyUrl,
    OpenInBrowser,
    Action(ActionId),
    Standard(Role),
}

pub fn options(updates: bool) -> MenuOptions<'static> {
    let platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Linux
    };
    MenuOptions {
        can_check_for_updates: updates,
        can_toggle_side_panel: true,
        ..MenuOptions::new(platform)
    }
}
const PAGE: [(&str, Command); 2] = [
    ("Copy URL", Command::CopyUrl),
    ("Open in browser", Command::OpenInBrowser),
];

fn menu(model: menu::Submenu, signed: bool) -> Menu {
    let page = PAGE
        .into_iter()
        .filter(|_| signed && model.label == "File")
        .map(|(label, command)| MenuItem::action(label, command));
    let print = (model.label == "File").then(|| MenuItem::action("Print…", Command::Print));
    Menu::new(model.label.clone()).items(page.chain(print).chain(model.items.into_iter().map(
        |item| match item {
            menu::MenuItem::Separator => MenuItem::separator(),
            menu::MenuItem::Submenu(m) => MenuItem::submenu(menu(m, signed)),
            menu::MenuItem::Action(a) => {
                MenuItem::action(a.label, Command::Action(a.id)).disabled(!a.enabled)
            }
            menu::MenuItem::Role { role, label } => {
                let command = Command::Standard(role);
                match role {
                    Role::Services => MenuItem::os_submenu(label, gpui::SystemMenuType::Services),
                    Role::Cut => MenuItem::os_action(label, command, OsAction::Cut),
                    Role::Copy => MenuItem::os_action(label, command, OsAction::Copy),
                    Role::Paste => MenuItem::os_action(label, command, OsAction::Paste),
                    Role::SelectAll => MenuItem::os_action(label, command, OsAction::SelectAll),
                    _ => MenuItem::action(label, command),
                }
            }
        },
    )))
}
fn shortcut(b: menu_keys::KeyBinding, mac: bool) -> String {
    let mut keys = String::new();
    if b.ctrl {
        keys.push_str(if mac { "cmd-" } else { "ctrl-" })
    }
    if b.alt {
        keys.push_str("alt-")
    }
    if b.shift {
        keys.push_str("shift-")
    }
    keys.push_str(&b.key);
    keys
}
pub fn install(cx: &mut App, events: Events, updates: bool) {
    let opts = options(updates);
    let mac = opts.platform == Platform::MacOs;
    let mut bindings = Vec::new();
    for b in menu_keys::key_bindings(MenuOptions {
        platform: Platform::Linux,
        ..opts
    }) {
        let id = b.action;
        let keys = if mac && id == ActionId::ToggleFullScreen {
            "ctrl-cmd-f".into()
        } else {
            shortcut(b, mac)
        };
        if let Ok(binding) =
            KeyBinding::load(&keys, Box::new(Command::Action(id)), None, false, None, cx)
        {
            bindings.push(binding)
        }
    }
    cx.bind_keys(bindings);
    cx.on_action(move |command: &Command, _| events.send(Event::Menu(*command)));
    set_menus(cx, false);
}

pub fn set_menus(cx: &mut App, signed: bool) {
    let updates = cx
        .try_global::<super::updates::Settings>()
        .is_some_and(|s| s.enabled);
    cx.set_menus(
        menu::build_menu(options(updates))
            .into_iter()
            .map(|m| menu(m, signed)),
    );
}
#[test]
fn shortcuts() {
    let bindings = menu_keys::key_bindings(MenuOptions::new(Platform::Linux));
    for (mac, prefix) in [(false, "ctrl-"), (true, "cmd-")] {
        assert!(bindings.iter().any(|b| b.action == ActionId::NewTask
            && shortcut(b.clone(), mac) == format!("{prefix}shift-n")));
    }
}

/// GPUI does not draw these menus on Windows and Linux. Keep their labels,
/// separators and enabled state identical to the system menu model.
pub fn menu_groups(updates: bool) -> Vec<menu::Submenu> {
    menu::build_menu(options(updates))
}

/// GPUI stores the application menu on Linux and Windows. Expose its
/// enabled commands to the shell's keyboard-accessible command palette.
pub fn commands(updates: bool, signed: bool) -> Vec<(String, Command)> {
    let mut commands = Vec::new();
    for group in menu::build_menu(options(updates)) {
        for item in group.items {
            let (name, command) = match item {
                menu::MenuItem::Action(a) if a.enabled => {
                    (a.label.to_owned(), Command::Action(a.id))
                }
                menu::MenuItem::Role { label, role } => (label, Command::Standard(role)),
                _ => continue,
            };
            commands.push((format!("{}  ·  {}", group.label, name), command));
        }
    }
    if signed {
        commands.extend(PAGE.map(|(label, command)| (format!("File  ·  {label}"), command)));
    }
    commands.push(("File  ·  Print…".into(), Command::Print));
    commands
}

pub(crate) fn edit(command: Command) -> Option<&'static str> {
    use Command::*;
    match command {
        Standard(Role::Copy) => Some("c"),
        Standard(Role::Cut) => Some("x"),
        Standard(Role::Paste | Role::PasteAndMatchStyle) => Some("v"),
        Standard(Role::SelectAll) => Some("a"),
        Standard(Role::Undo) | Action(ActionId::Undo) => Some("z"),
        Standard(Role::Redo) | Action(ActionId::Redo) => Some("shift-z"),
        _ => None,
    }
}
#[test]
fn update_menu_gate() {
    for enabled in [false, true] {
        assert_eq!(
            commands(enabled, false)
                .iter()
                .any(|(_, c)| *c == Command::Action(ActionId::CheckForUpdates)),
            enabled
        );
    }
    for (label, action) in PAGE {
        let entry = (format!("File  ·  {label}"), action);
        assert!(commands(false, true).contains(&entry));
        assert!(!commands(true, false).contains(&entry));
    }
    assert_eq!(edit(Command::Standard(Role::Copy)), Some("c"));
    assert_eq!(edit(Command::Action(ActionId::Close)), None);
}

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{CMD_OR_CTRL, Code, HotKey, Modifiers},
};

fn quick_create() -> HotKey {
    HotKey::new(Some(CMD_OR_CTRL | Modifiers::SHIFT), Code::KeyN)
}

fn dispatch_global(events: &Events, event: GlobalHotKeyEvent) {
    if event.id == quick_create().id() && event.state == HotKeyState::Pressed {
        events.send(Event::Menu(Command::Action(ActionId::NewTask)));
    }
}

// Keep the in-window key binding when another application owns this chord.
pub(crate) fn register_global(events: Events) -> Option<GlobalHotKeyManager> {
    if cfg!(feature = "preview") {
        return None;
    }
    let manager = GlobalHotKeyManager::new().ok()?;
    manager.register(quick_create()).ok()?;
    GlobalHotKeyEvent::set_event_handler(Some(move |event| dispatch_global(&events, event)));
    Some(manager)
}

#[test]
fn quick_create_only_fires_on_press() {
    let (events, mut inbox) = super::channel();
    let id = quick_create().id();
    for (id, state) in [
        (id, HotKeyState::Pressed),
        (id, HotKeyState::Released),
        (id + 1, HotKeyState::Pressed),
    ] {
        dispatch_global(&events, GlobalHotKeyEvent { id, state });
    }
    assert_eq!(
        inbox.drain().collect::<Vec<_>>(),
        [Event::Menu(Command::Action(ActionId::NewTask))]
    );
}
