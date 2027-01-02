// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{ActionId, Event, Events, Role};
use agentrq_desktop_core::{
    menu::{self, MenuOptions, Platform},
    menu_keys,
};
use gpui::{App, KeyBinding, Menu, MenuItem, OsAction};

/// An action shared between native menus and the command palette.
#[derive(Debug, Clone, Copy, PartialEq, gpui::Action)]
#[action(no_json)]
pub enum Command {
    /// Print the visible window.
    Print,
    /// Copy the current page address.
    CopyUrl,
    /// Open the current page externally.
    OpenInBrowser,
    /// Dispatch a named application action.
    Action(ActionId),
    /// Dispatch an operating system menu role.
    Standard(Role),
}

/// An item that is off. AppKit greys out what nothing handles, and ignores
/// GPUI's own disabled flag.
#[derive(Debug, Clone, PartialEq, gpui::Action)]
#[action(no_json)]
struct Unavailable;

pub fn options(updates: bool) -> MenuOptions<'static> {
    let platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Linux
    };
    MenuOptions {
        app_name: super::PRODUCT,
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
    let file = model.label == "File";
    let page = PAGE
        .into_iter()
        .filter(|_| signed && file)
        .map(|(label, command)| MenuItem::action(label, command));
    let print = file.then(|| MenuItem::action("Print…", Command::Print));
    Menu::new(model.label).items(page.chain(print).chain(model.items.into_iter().map(|item| {
        match item {
            menu::MenuItem::Separator => MenuItem::separator(),
            menu::MenuItem::Submenu(m) => MenuItem::submenu(menu(m, signed)),
            menu::MenuItem::Action(a) if !a.enabled => {
                MenuItem::action(a.label, Unavailable).disabled(true)
            }
            menu::MenuItem::Action(a) => MenuItem::action(a.label, Command::Action(a.id)),
            menu::MenuItem::Role { role, label } => {
                let command = Command::Standard(role);
                match role {
                    Role::Services => MenuItem::os_submenu(label, gpui::SystemMenuType::Services),
                    Role::Cut => MenuItem::os_action(label, command, OsAction::Cut),
                    Role::Copy => MenuItem::os_action(label, command, OsAction::Copy),
                    Role::Paste => MenuItem::os_action(label, command, OsAction::Paste),
                    Role::SelectAll => MenuItem::os_action(label, command, OsAction::SelectAll),
                    // The app speaks nothing itself, so the items stay visible but off.
                    Role::StartSpeaking | Role::StopSpeaking => {
                        MenuItem::action(label, Unavailable).disabled(true)
                    }
                    _ => MenuItem::action(label, command),
                }
            }
        }
    })))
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
/// The keys AppKit gives the standard items. GPUI shows a menu key only for
/// an action the keymap binds.
fn standard_key(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Hide => "cmd-h",
        Role::HideOthers => "alt-cmd-h",
        Role::Quit => "cmd-q",
        Role::Close => "cmd-w",
        Role::Minimize => "cmd-m",
        Role::Undo => "cmd-z",
        Role::Redo => "shift-cmd-z",
        Role::Cut => "cmd-x",
        Role::Copy => "cmd-c",
        Role::Paste => "cmd-v",
        Role::PasteAndMatchStyle => "alt-shift-cmd-v",
        Role::SelectAll => "cmd-a",
        _ => return None,
    })
}

/// No view has this context, so the focused editor, terminal or web page sees
/// the key first. The menu bar takes what they leave.
const MENU_ONLY: &str = "MenuBarOnly";

fn standard_bindings(items: &[menu::MenuItem]) -> Vec<KeyBinding> {
    items
        .iter()
        .flat_map(|item| match item {
            menu::MenuItem::Role { role, .. } => standard_key(*role)
                .map(|key| KeyBinding::new(key, Command::Standard(*role), Some(MENU_ONLY)))
                .into_iter()
                .collect(),
            menu::MenuItem::Action(a) if a.id == ActionId::FindInTask => vec![KeyBinding::new(
                "cmd-f",
                Command::Action(a.id),
                Some(MENU_ONLY),
            )],
            menu::MenuItem::Submenu(m) => standard_bindings(&m.items),
            _ => Vec::new(),
        })
        .collect()
}

fn application_keys(opts: MenuOptions<'_>) -> Vec<menu_keys::KeyBinding> {
    let mut keys = menu_keys::key_bindings(MenuOptions {
        platform: Platform::Linux,
        ..opts
    });
    if opts.platform == Platform::MacOs {
        // AppKit displays GPUI's first binding. Bind the logical character
        // (including keypad + and unshifted + on German layouts) first.
        keys.sort_by_key(|b| !(b.action == ActionId::ZoomIn && b.key == "+" && !b.shift));
    }
    keys
}

#[test]
fn mac_zoom_displays_plus_and_accepts_both_characters() {
    let keys = |platform| {
        application_keys(MenuOptions::new(platform))
            .into_iter()
            .filter(|b| b.action == ActionId::ZoomIn)
            .map(|b| shortcut(b, platform == Platform::MacOs))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(Platform::MacOs), ["cmd-+", "cmd-=", "cmd-shift-+"]);
    assert_eq!(keys(Platform::Linux), ["ctrl-=", "ctrl-shift-+", "ctrl-+"]);
}

#[test]
fn application_menu_uses_the_installed_product_for_every_role() {
    let name = if cfg!(feature = "preview") {
        "AgentRQ Preview"
    } else {
        "AgentRQ"
    };
    let groups = menu::build_menu(MenuOptions {
        platform: Platform::MacOs,
        ..options(false)
    });
    assert_eq!(groups[0].label, name);
    for (wanted, verb) in [
        (Role::About, "About"),
        (Role::Hide, "Hide"),
        (Role::Quit, "Quit"),
    ] {
        assert!(
            groups[0]
                .items
                .iter()
                .any(|item| matches!(item, menu::MenuItem::Role {role,label}
            if *role == wanted && label == &format!("{verb} {name}")))
        );
    }
}

// Tauri installs resources beside the Windows executable, in the app's
// Resources directory on macOS, and under usr/lib in both Linux layouts.
// Resolve from the running binary so an AppImage opens its own inventory.
fn licence_path(exe: &std::path::Path, platform: Platform) -> Option<std::path::PathBuf> {
    let bin = exe.parent()?;
    let dir = match platform {
        Platform::Windows => bin.to_owned(),
        Platform::MacOs => bin.parent()?.join("Resources"),
        Platform::Linux => bin.parent()?.join("lib").join(super::PRODUCT),
    };
    Some(dir.join("THIRD-PARTY-LICENSES.txt"))
}

pub(super) fn open_licences(w: &mut gpui::Window, cx: &mut App) {
    if let Some(file) = std::env::current_exe()
        .ok()
        .and_then(|exe| licence_path(&exe, options(false).platform))
        .filter(|file| file.is_file())
    {
        cx.open_with_system(&file);
    } else {
        drop(w.prompt(
            gpui::PromptLevel::Warning,
            "Open source licences",
            Some("This installation is missing THIRD-PARTY-LICENSES.txt."),
            &["OK"],
            cx,
        ));
    }
}

#[test]
fn licences_follow_the_installed_executable() {
    use std::path::Path;
    for (platform, exe, dir) in [
        (
            Platform::Windows,
            "Program Files/App/app.exe",
            "Program Files/App",
        ),
        (
            Platform::MacOs,
            "App.app/Contents/MacOS/app",
            "App.app/Contents/Resources",
        ),
        (Platform::Linux, "/usr/bin/app", "/usr/lib"),
        (
            Platform::Linux,
            "/tmp/mount/usr/bin/app",
            "/tmp/mount/usr/lib",
        ),
    ] {
        let mut expected = Path::new(dir).to_owned();
        if platform == Platform::Linux {
            expected.push(super::PRODUCT);
        }
        expected.push("THIRD-PARTY-LICENSES.txt");
        assert_eq!(licence_path(Path::new(exe), platform), Some(expected));
    }
    assert!(commands(false, false).contains(&(
        "Help  ·  Open source licences".into(),
        Command::Action(ActionId::OpenLicences),
    )));
}

/// Register application shortcuts and initial menus before the first event.
pub fn install(cx: &mut App, events: Events, updates: bool) {
    // Before the first event of the run, so the click that started the app counts.
    #[cfg(target_os = "macos")]
    {
        events.watch_clicks(cx);
        crate::macos::plain_letters();
    }
    let opts = options(updates);
    let mac = opts.platform == Platform::MacOs;
    let mut bindings = Vec::new();
    for b in application_keys(opts) {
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
    if mac {
        for group in menu::build_menu(opts) {
            bindings.extend(standard_bindings(&group.items));
        }
    }
    cx.bind_keys(bindings);
    cx.on_action(move |command: &Command, _| events.send(Event::Menu(*command)));
    set_menus(cx, false);
}

/// Rebuild menus for the current sign-in and update state.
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
        Action(ActionId::FindInTask) => Some("f"),
        Standard(Role::Copy) => Some("c"),
        Standard(Role::Cut) => Some("x"),
        Standard(Role::Paste) => Some("v"),
        Standard(Role::PasteAndMatchStyle) => Some("shift-v"),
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
    assert_eq!(
        edit(Command::Standard(Role::PasteAndMatchStyle)),
        Some("shift-v")
    );
    assert_eq!(edit(Command::Action(ActionId::Close)), None);
}

#[test]
fn mac_menu_keys_are_shown_but_left_to_the_focused_view() {
    let mac = MenuOptions::new(Platform::MacOs);
    let bindings: Vec<_> = menu::build_menu(mac)
        .iter()
        .flat_map(|group| standard_bindings(&group.items))
        .collect();
    let keys = |role: Role| {
        let found: Vec<_> = bindings
            .iter()
            .filter(|b| b.action().partial_eq(&Command::Standard(role)))
            .collect();
        assert_eq!(found.len(), 1, "{role:?}");
        assert!(found[0].predicate().is_some(), "{role:?}");
        let stroke = &found[0].keystrokes()[0];
        (stroke.key().to_owned(), *stroke.modifiers())
    };
    for (role, key) in [
        (Role::Hide, "cmd-h"),
        (Role::HideOthers, "alt-cmd-h"),
        (Role::Quit, "cmd-q"),
        (Role::Close, "cmd-w"),
        (Role::Minimize, "cmd-m"),
        (Role::Undo, "cmd-z"),
        (Role::Redo, "cmd-shift-z"),
        (Role::Cut, "cmd-x"),
        (Role::Copy, "cmd-c"),
        (Role::Paste, "cmd-v"),
        (Role::PasteAndMatchStyle, "alt-cmd-shift-v"),
        (Role::SelectAll, "cmd-a"),
    ] {
        let wanted = gpui::Keystroke::parse(key).unwrap();
        assert_eq!(keys(role), (wanted.key, wanted.modifiers));
    }
    assert_eq!(standard_key(Role::About), None);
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
