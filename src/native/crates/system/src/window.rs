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

/// Fit saved bounds to the available displays and choose a launch monitor.
pub fn restore(root: &Path, cx: &App) -> (WindowBounds, Option<gpui::DisplayId>) {
    let installed = super::installed_profiles();
    let s = initial_state(root, installed.as_deref().and_then(Path::parent));
    let primary = cx.primary_display().map(|d| d.visible_bounds());
    let areas: Vec<_> = cx.displays().iter().map(|d| d.visible_bounds()).collect();
    #[cfg(target_os = "linux")]
    let (primary, areas) = primary
        .and_then(x11_areas)
        .map(|v| (v.first().copied(), v))
        .unwrap_or((primary, areas));
    let displays = areas.into_iter().map(rect).collect::<Vec<_>>();
    let p = state::clamp_to_displays(
        Some(state::Bounds {
            x: s.x,
            y: s.y,
            width: Some(s.width),
            height: Some(s.height),
        }),
        &displays,
    );
    let dimensions = size(px(p.width as f32), px(p.height as f32));
    let b = match (p.x, p.y) {
        (Some(x), Some(y)) => Bounds::new(point(px(x as f32), px(y as f32)), dimensions),
        _ => primary.map_or_else(
            || Bounds::centered(None, dimensions, cx),
            |work| centered(work, dimensions),
        ),
    };
    // GPUI otherwise interprets explicit coordinates using the primary DPI.
    let display = cx
        .primary_display()
        .filter(|d| d.visible_bounds().contains(&b.center()))
        .or_else(|| {
            cx.displays()
                .into_iter()
                .find(|d| d.visible_bounds().contains(&b.center()))
        });
    let id = display.as_ref().map(|d| d.id());
    #[cfg(windows)]
    let b = display.map_or(b, |d| win_frame::client(b, d.as_ref()));
    if s.maximized {
        (WindowBounds::Maximized(b), id)
    } else {
        (WindowBounds::Windowed(b), id)
    }
}

// GPUI exposes the whole X screen. Intersect its desktop work area
// with the active monitors so a panel or a gap cannot hide the title bar.
#[cfg(target_os = "linux")]
fn x11_areas(screen: Bounds<Pixels>) -> Option<Vec<Bounds<Pixels>>> {
    use x11rb::{
        connection::Connection,
        protocol::{
            randr,
            xproto::{AtomEnum, ConnectionExt},
        },
    };
    let (conn, index) = x11rb::connect(None).ok()?;
    let root = &conn.setup().roots[index];
    let scale = screen.size.width.as_f32() / f32::from(root.width_in_pixels);
    let bounds = |x: i32, y: i32, width: u32, height: u32| {
        Bounds::new(
            point(px(x as f32 * scale), px(y as f32 * scale)),
            size(px(width as f32 * scale), px(height as f32 * scale)),
        )
    };
    let read = |name: &[u8], offset, length| {
        let atom = conn.intern_atom(true, name).ok()?.reply().ok()?.atom;
        if atom == 0 {
            return None;
        }
        conn.get_property(false, root.root, atom, AtomEnum::CARDINAL, offset, length)
            .ok()?
            .reply()
            .ok()
    };
    let desktop = read(b"_NET_CURRENT_DESKTOP", 0, 1)
        .and_then(|v| v.value32()?.next())
        .unwrap_or(0);
    let work = read(b"_NET_WORKAREA", desktop.saturating_mul(4), 4)
        .and_then(|v| {
            let mut a = v.value32()?;
            Some(
                bounds(a.next()? as i32, a.next()? as i32, a.next()?, a.next()?).intersect(&screen),
            )
        })
        .filter(|b| !b.is_empty())
        .unwrap_or(screen);
    let monitors = randr::get_monitors(&conn, root.root, true)
        .ok()
        .and_then(|v| v.reply().ok())
        .map(|v| v.monitors)
        .unwrap_or_default();
    Some(monitor_areas(
        work,
        monitors.into_iter().map(|m| {
            (
                m.primary,
                bounds(m.x.into(), m.y.into(), m.width.into(), m.height.into()),
            )
        }),
    ))
}

#[cfg(target_os = "linux")]
fn monitor_areas(
    work: Bounds<Pixels>,
    monitors: impl Iterator<Item = (bool, Bounds<Pixels>)>,
) -> Vec<Bounds<Pixels>> {
    let mut areas = Vec::new();
    for (primary, monitor) in monitors {
        let area = monitor.intersect(&work);
        if !area.is_empty() {
            areas.insert(if primary { 0 } else { areas.len() }, area);
        }
    }
    if areas.is_empty() {
        areas.push(work)
    }
    areas
}

#[cfg(target_os = "linux")]
#[test]
fn x11_excludes_panels_and_absent_monitors_and_centers_on_the_primary() {
    let work = Bounds::new(point(px(0.), px(40.)), size(px(2000.), px(800.)));
    let monitor = |x| Bounds::new(point(px(x), px(0.)), size(px(1000.), px(840.)));
    let areas = monitor_areas(
        work,
        [
            (false, monitor(0.)),
            (true, monitor(1000.)),
            (false, monitor(2000.)),
        ]
        .into_iter(),
    );
    assert_eq!(areas.len(), 2);
    assert_eq!(areas[0].origin, point(px(1000.), px(40.)));
    assert_eq!(areas[1].size.height, px(800.));
    assert_eq!(monitor_areas(work, std::iter::empty()), [work]);
}

fn centered(work: Bounds<Pixels>, requested: gpui::Size<Pixels>) -> Bounds<Pixels> {
    let width = work.size.width.min(requested.width);
    let height = work.size.height.min(requested.height);
    Bounds::new(
        point(
            work.left() + (work.size.width - width) / 2.,
            work.top() + (work.size.height - height) / 2.,
        ),
        size(width, height),
    )
}

#[test]
fn first_launch_and_missing_display_fit_the_work_area() {
    let work = Bounds::new(point(px(5.), px(31.)), size(px(1024.), px(680.)));
    assert_eq!(centered(work, size(px(1400.), px(900.))), work);
    assert_eq!(
        centered(work, size(px(980.), px(620.))).origin,
        point(px(27.), px(61.))
    );
}

// GPUI uses half the non-client extent on each side when converting
// WINDOWPLACEMENT to client bounds. Persist the native outer frame instead.
#[cfg(any(windows, test))]
fn client_bounds(mut frame: Bounds<Pixels>, r: [i32; 4], dpi: u32) -> Bounds<Pixels> {
    let logical = |x: i32| px(x as f32 * 96. / dpi as f32);
    let (dx, dy) = (r[2] - r[0], r[3] - r[1]);
    frame.origin += point(logical(dx / 2), logical(dy / 2));
    frame.size.width -= logical(dx);
    frame.size.height -= logical(dy);

    frame
}

#[test]
fn windows_border_offsets_use_monitor_dpi_and_round_down_at_the_top() {
    let frame = Bounds::new(point(px(0.), px(0.)), size(px(996.), px(659.)));
    let normal = client_bounds(frame, [-8, -31, 8, 8], 96);
    assert_eq!(normal.origin, point(px(8.), px(19.)));
    assert_eq!(normal.size, size(px(980.), px(620.)));
    let scaled = client_bounds(frame, [-16, -62, 16, 16], 192);
    assert_eq!(scaled.origin, point(px(8.), px(19.5)));
    assert_eq!(scaled.size, normal.size);
}

#[cfg(windows)]
mod win_frame {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    // SAFETY: HWND is pointer-sized and RECT is four consecutive signed LONGs.
    #[link(name = "user32")]
    unsafe extern "system" {
        unsafe fn GetWindowRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;

        unsafe fn AdjustWindowRectExForDpi(
            rect: *mut [i32; 4],
            style: u32,
            menu: i32,
            ex: u32,
            dpi: u32,
        ) -> i32;
    }
    // SAFETY: HMONITOR is pointer-sized, the DPI outputs are UINTs and HRESULT is signed.
    #[link(name = "shcore")]
    unsafe extern "system" {
        unsafe fn GetDpiForMonitor(monitor: isize, kind: i32, x: *mut u32, y: *mut u32) -> i32;
    }
    pub(super) fn client(
        mut frame: Bounds<Pixels>,
        display: &dyn gpui::PlatformDisplay,
    ) -> Bounds<Pixels> {
        // GetWindowRect uses screen coordinates, WINDOWPLACEMENT uses workspace coordinates.
        frame.origin -= display.visible_bounds().origin - display.bounds().origin;
        let (mut dpi, mut vertical) = (96, 96);
        // SAFETY: GPUI's Windows display ID is its HMONITOR. Both outputs are writable.
        if unsafe { GetDpiForMonitor(u64::from(display.id()) as isize, 0, &mut dpi, &mut vertical) }
            != 0
        {
            dpi = 96;
        }
        let mut r = [0; 4];
        // SAFETY: writable RECT, WS_OVERLAPPEDWINDOW, no native menu.
        if unsafe { AdjustWindowRectExForDpi(&mut r, 0x00cf0000, 0, 0, dpi) } != 0 {
            return client_bounds(frame, r, dpi);
        }
        frame
    }
    pub fn outer(w: &gpui::Window) -> Option<Bounds<Pixels>> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).ok()?.as_raw()
        else {
            return None;
        };
        let mut r = [0; 4];
        // SAFETY: borrowed live HWND and writable four-LONG RECT.
        if unsafe { GetWindowRect(handle.hwnd.get(), &mut r) } == 0 || r[0] <= -32000 {
            return None;
        }
        let logical = |x: i32| px(x as f32 / w.scale_factor());
        Some(Bounds::new(
            point(logical(r[0]), logical(r[1])),
            size(logical(r[2] - r[0]), logical(r[3] - r[1])),
        ))
    }
}

/// Read the frame used for persistence, including non-client areas on Windows.
pub fn frame_bounds(w: &gpui::Window) -> WindowBounds {
    let bounds = w.window_bounds();
    #[cfg(windows)]
    if matches!(bounds, WindowBounds::Windowed(_))
        && let Some(frame) = win_frame::outer(w)
    {
        return WindowBounds::Windowed(frame);
    }
    bounds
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

pub(super) fn save_window(root: &Path, window: &gpui::Window) {
    let bounds = frame_bounds(window);
    #[cfg(target_os = "macos")]
    let bounds = mac_bounds(bounds, window.viewport_size());
    if let Err(error) = save(root, bounds) {
        eprintln!("[window] cannot save bounds: {}", error.kind());
    }
}

/// Save normal or maximized bounds, ignoring transient fullscreen geometry.
///
/// # Errors
/// Returns a storage error if the state cannot be written.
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
/// Ask for files and return None on cancellation.
///
/// # Errors
/// Fails if the chooser or its response channel fails.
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
/// Ask for a destination and return None on cancellation.
///
/// # Errors
/// Fails if the chooser or its response channel fails.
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
/// Desktop content scale in percent.
pub struct Zoom(u32);
impl Default for Zoom {
    fn default() -> Self {
        Self(100)
    }
}
impl Zoom {
    /// Convert the current percentage to a scale factor.
    pub fn factor(&self) -> f32 {
        self.0 as f32 / 100.
    }
    /// Apply a zoom command, ignoring unrelated actions.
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

/// Invoke the system emoji picker for the active composer with Win + period.
#[cfg(windows)]
pub fn show_emoji(window: &gpui::Window) {
    // SAFETY: two BYTEs, DWORD flags and a pointer-sized ULONG_PTR, all by value.
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn keybd_event(key: u8, scan: u8, flags: u32, extra: usize);
    }
    if window.is_window_active() {
        const WIN: u8 = 0x5b;
        const PERIOD: u8 = 0xbe;
        const KEY_UP: u32 = 2;
        // Release both keys before returning to the event loop.
        keybd_event(WIN, 0, 0, 0);
        keybd_event(PERIOD, 0, 0, 0);
        keybd_event(PERIOD, 0, KEY_UP, 0);
        keybd_event(WIN, 0, KEY_UP, 0);
    }
}

/// Keep native caption controls, hit testing and window geometry under OS control.
/// macOS draws the bar inside the client area.
pub fn shade_caption(_window: &gpui::Window, _dark: bool) {
    #[cfg(any(windows, target_os = "linux"))]
    let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(_window) else {
        return;
    };
    #[cfg(windows)]
    if let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const u32, size: u32) -> i32;
        }
        // Immersive dark mode also works on versions predating caption colors.
        const DEFAULT: u32 = 0xffff_ffff;
        for (attr, value) in [
            (20, u32::from(_dark)),
            (35, if _dark { 0 } else { DEFAULT }),
            (36, if _dark { 0xffffff } else { DEFAULT }),
        ] {
            // SAFETY: the live window owns the handle and each attribute takes a DWORD.
            unsafe { DwmSetWindowAttribute(h.hwnd.get(), attr, &value, 4) };
        }
    }
    #[cfg(target_os = "linux")]
    if let raw_window_handle::RawWindowHandle::Xcb(h) = handle.as_raw() {
        use x11rb::{
            protocol::xproto::{ConnectionExt, PropMode},
            wrapper::ConnectionExt as _,
        };
        // X11 and XWayland window managers that style server decorations per window.
        let Ok((conn, _)) = x11rb::connect(None) else {
            return;
        };
        let atom = |name: &[u8]| Some(conn.intern_atom(false, name).ok()?.reply().ok()?.atom);
        if let (Some(key), Some(utf8)) = (atom(b"_GTK_THEME_VARIANT"), atom(b"UTF8_STRING")) {
            let result = if _dark {
                conn.change_property8(PropMode::REPLACE, h.window.get(), key, utf8, b"dark")
            } else {
                conn.delete_property(h.window.get(), key)
            };
            if let Ok(cookie) = result {
                let _ = cookie.check();
            }
        }
    }
}
