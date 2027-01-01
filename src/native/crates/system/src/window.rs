// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use agentrq_desktop_core::window_state::{
    self as state, WindowState, WindowStateFile, WindowStateStore,
};
use gpui::{App, Bounds, PathPromptOptions, Pixels, WindowBounds, point, px, size};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

struct File(PathBuf);
impl WindowStateFile for File {
    fn read_file(&self) -> io::Result<String> {
        fs::read_to_string(&self.0)
    }
    fn write_file(&self, contents: &str) -> io::Result<()> {
        fs::write(&self.0, contents)
    }
}
fn store(root: &Path) -> WindowStateStore<File> {
    WindowStateStore::new(File(root.join(state::WINDOW_STATE_FILENAME)))
}
fn rect(b: Bounds<Pixels>) -> state::Rect {
    state::Rect {
        x: f32::from(b.origin.x) as f64,
        y: f32::from(b.origin.y) as f64,
        width: f32::from(b.size.width) as f64,
        height: f32::from(b.size.height) as f64,
    }
}
// Read the previous installation only until this app saves its own bounds.
// The normal display clamp below also handles monitors removed since upgrade.
fn initial_state(root: &Path, installed: Option<&Path>) -> WindowState {
    if !cfg!(feature = "preview")
        && !root.join(state::WINDOW_STATE_FILENAME).exists()
        && let Some(dir) = installed
    {
        return store(dir).load();
    }
    store(root).load()
}

#[test]
fn existing_bounds_take_precedence_over_import() {
    let old = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let default = initial_state(root.path(), None);
    let previous = WindowState {
        x: Some(100.0),
        y: Some(80.0),
        maximized: true,
        ..default
    };
    store(old.path()).save(&previous).unwrap();
    let read = || initial_state(root.path(), Some(old.path()));
    assert_eq!(
        read(),
        if cfg!(feature = "preview") {
            default
        } else {
            previous
        }
    );
    store(root.path()).save(&default).unwrap();
    assert_eq!(read(), default);
    assert_eq!(store(old.path()).load(), previous);
}

pub fn restore(root: &Path, cx: &App) -> WindowBounds {
    let installed = super::installed_profiles();
    let s = initial_state(root, installed.as_deref().and_then(Path::parent));
    let displays = cx
        .displays()
        .iter()
        .map(|d| rect(d.bounds()))
        .collect::<Vec<_>>();
    let p = state::clamp_to_displays(
        Some(state::Bounds {
            x: s.x,
            y: s.y,
            width: Some(s.width),
            height: Some(s.height),
        }),
        &displays,
    );
    let size = size(px(p.width as f32), px(p.height as f32));
    let b = match (p.x, p.y) {
        (Some(x), Some(y)) => Bounds::new(point(px(x as f32), px(y as f32)), size),
        _ => Bounds::centered(None, size, cx),
    };
    if s.maximized {
        WindowBounds::Maximized(b)
    } else {
        WindowBounds::Windowed(b)
    }
}
// AppKit reports the outer frame, but GPUI opens a Mac window at that
// origin with a content size. Saving the frame adds a title bar on restart.
#[cfg(any(target_os = "macos", test))]
fn mac_bounds(bounds: WindowBounds, content: gpui::Size<Pixels>) -> WindowBounds {
    match bounds {
        WindowBounds::Windowed(frame) => WindowBounds::Windowed(Bounds::new(frame.origin, content)),
        other => other,
    }
}

pub(super) fn save_window(root: &Path, window: &gpui::Window) -> io::Result<()> {
    let bounds = window.window_bounds();
    #[cfg(target_os = "macos")]
    let bounds = mac_bounds(bounds, window.viewport_size());
    save(root, bounds)
}

pub fn save(root: &Path, bounds: WindowBounds) -> io::Result<()> {
    if matches!(bounds, WindowBounds::Fullscreen(_)) {
        return Ok(());
    }
    let b = rect(bounds.get_bounds());
    store(root).save(&WindowState {
        x: Some(b.x),
        y: Some(b.y),
        width: b.width,
        height: b.height,
        maximized: matches!(bounds, WindowBounds::Maximized(_)),
    })
}
pub fn open_files(
    cx: &App,
    multiple: bool,
) -> impl Future<Output = io::Result<Option<Vec<PathBuf>>>> + use<> {
    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple,
        prompt: None,
    });
    async move {
        rx.await
            .map_err(io::Error::other)?
            .map_err(io::Error::other)
    }
}
pub fn save_file(
    cx: &App,
    dir: &Path,
    name: &str,
) -> impl Future<Output = io::Result<Option<PathBuf>>> + use<> {
    let rx = cx.prompt_for_new_path(dir, Some(name));
    async move {
        rx.await
            .map_err(io::Error::other)?
            .map_err(io::Error::other)
    }
}
pub struct Zoom(u32);
impl Default for Zoom {
    fn default() -> Self {
        Self(100)
    }
}
impl Zoom {
    pub fn factor(&self) -> f32 {
        self.0 as f32 / 100.
    }
    pub fn apply(&mut self, action: super::ActionId) {
        if let Some(direction) = action.zoom_direction() {
            let next = agentrq_desktop_core::window_view::next_zoom(self.0, direction);
            self.0 = next.min(200);
        }
    }
}
#[test]
fn mac_restore_uses_content_size_only_for_a_normal_window() {
    let frame = Bounds::new(point(px(33.), px(47.)), size(px(980.), px(650.)));
    let content = size(px(980.), px(620.));
    assert_eq!(
        mac_bounds(WindowBounds::Windowed(frame), content),
        WindowBounds::Windowed(Bounds::new(frame.origin, content))
    );
    for bounds in [
        WindowBounds::Maximized(frame),
        WindowBounds::Fullscreen(frame),
    ] {
        assert_eq!(mac_bounds(bounds, content), bounds);
    }
}

#[test]
fn geometry() {
    let root = std::env::temp_dir().join(format!("rq-geometry-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let bounds = Bounds::new(point(px(33.), px(47.)), size(px(1200.), px(800.)));
    save(&root, WindowBounds::Maximized(bounds)).unwrap();
    save(&root, WindowBounds::Fullscreen(bounds)).unwrap();
    let s = store(&root).load();
    assert_eq!(
        (s.x, s.y, s.width, s.height, s.maximized),
        (Some(33.), Some(47.), 1200., 800., true)
    );
    fs::remove_file(root.join(state::WINDOW_STATE_FILENAME)).unwrap();
    fs::remove_dir(root).unwrap();
}
