// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Windows reports show/hide and minimize to GPUI, but a covered window
//! remains visible. Recheck opaque windows in front only on window events.
type Rect = [i32; 4];

fn subtract(visible: &mut Vec<Rect>, [x, y, right, bottom]: Rect) {
    for [l, t, r, b] in std::mem::take(visible) {
        let (a, c, d, e) = (l.max(x), t.max(y), r.min(right), b.min(bottom));
        if d <= a || e <= c {
            visible.push([l, t, r, b]);
            continue;
        }
        visible.extend(
            [[l, t, r, c], [l, e, r, b], [l, c, a, e], [d, c, r, e]]
                .into_iter()
                .filter(|[x, y, r, b]| x < r && y < b),
        );
    }
}

#[test]
fn coverage_needs_every_pixel_including_between_windows() {
    let mut parts = vec![[-100, 0, 100, 100]];
    subtract(&mut parts, [100, 0, 200, 100]);
    assert_eq!(parts, [[-100, 0, 100, 100]]);
    subtract(&mut parts, [-90, 10, 90, 90]);
    assert_eq!(parts.len(), 4);
    subtract(&mut parts, [-101, -10, 0, 110]);
    subtract(&mut parts, [1, 0, 100, 100]);
    assert_eq!(parts, [[0, 0, 1, 10], [0, 90, 1, 100]]);
    subtract(&mut parts, [0, 0, 1, 100]);
    assert!(parts.is_empty());
}

#[cfg(windows)]
pub use win::observe_coverage;

#[cfg(windows)]
mod win {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{cell::RefCell, collections::HashMap};

    type Hook = unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32);
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWinEventHook(
            first: u32,
            last: u32,
            module: isize,
            callback: Hook,
            process: u32,
            thread: u32,
            flags: u32,
        ) -> isize;
        fn UnhookWinEvent(hook: isize) -> i32;
        fn EnumWindows(
            callback: unsafe extern "system" fn(isize, isize) -> i32,
            data: isize,
        ) -> i32;
        fn IsWindowVisible(hwnd: isize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: isize,
            attr: u32,
            out: *mut std::ffi::c_void,
            len: u32,
        ) -> i32;
    }

    fn frame(hwnd: isize) -> Option<Rect> {
        let mut rect = [0i32; 4];
        // SAFETY: DWMWA_EXTENDED_FRAME_BOUNDS writes a RECT, excluding invisible borders.
        (unsafe { DwmGetWindowAttribute(hwnd, 9, rect.as_mut_ptr().cast(), 16) } == 0)
            .then_some(rect)
    }

    struct Search {
        target: isize,
        parts: Vec<Rect>,
    }
    unsafe extern "system" fn visit(hwnd: isize, data: isize) -> i32 {
        // SAFETY: EnumWindows calls synchronously with the live Search below.
        let search = unsafe { &mut *(data as *mut Search) };
        if hwnd == search.target {
            return 0;
        }
        let mut cloaked = 0u32;
        // SAFETY: borrowed HWND. DWMWA_CLOAKED writes a DWORD. Ignore layered
        // or transparent windows since their bounds need not be opaque.
        if unsafe {
            IsWindowVisible(hwnd) != 0
                && IsIconic(hwnd) == 0
                && GetWindowLongW(hwnd, -20) & 0x80020 == 0
                && DwmGetWindowAttribute(hwnd, 14, (&raw mut cloaked).cast(), 4) == 0
        } && cloaked == 0
            && let Some(rect) = frame(hwnd)
        {
            subtract(&mut search.parts, rect);
        }
        i32::from(!search.parts.is_empty())
    }

    fn covered(target: isize) -> bool {
        let Some(bounds) = frame(target) else {
            return false;
        };
        let mut search = Search {
            target,
            parts: vec![bounds],
        };
        // SAFETY: the callback stops at our HWND or when no area remains.
        unsafe {
            EnumWindows(visit, (&raw mut search) as isize);
        }
        search.parts.is_empty()
    }

    thread_local! {
        static SIGNALS: RefCell<HashMap<isize,async_channel::Sender<()>>> = RefCell::default();
    }

    unsafe extern "system" fn changed(
        hook: isize,
        _: u32,
        _: isize,
        object: i32,
        child: i32,
        _: u32,
        _: u32,
    ) {
        if object == 0 && child == 0 {
            SIGNALS.with(|signals| {
                if let Some(tx) = signals.borrow().get(&hook) {
                    let _ = tx.try_send(());
                }
            });
        }
    }

    pub fn observe_coverage<T: 'static>(
        w: &gpui::Window,
        cx: &mut gpui::Context<T>,
        set: fn(&mut gpui::Window, bool),
    ) {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let hwnd = handle.hwnd.get();
        let (tx, rx) = async_channel::bounded(1);
        // Foreground, minimize/restore, show/hide/reorder, move/resize, cloak/uncloak.
        for (first, last) in [
            (3, 3),
            (0x16, 0x17),
            (0x8001, 0x8004),
            (0x800b, 0x800b),
            (0x8017, 0x8018),
        ] {
            // SAFETY: out-of-context hooks run on this UI thread. The
            // callback is static and never re-enters GPUI from WinEvent.
            let hook = unsafe { SetWinEventHook(first, last, 0, changed, 0, 0, 0) };
            if hook != 0 {
                SIGNALS.with(|signals| signals.borrow_mut().insert(hook, tx.clone()));
                cx.on_release(move |_, _| {
                    SIGNALS.with(|signals| signals.borrow_mut().remove(&hook));
                    // SAFETY: single owner, released on the installing thread.
                    unsafe {
                        UnhookWinEvent(hook);
                    }
                })
                .detach();
            }
        }
        let _ = tx.try_send(());
        cx.spawn_in(w, async move |_, cx| {
            while rx.recv().await.is_ok() {
                if cx
                    .update(|w, _| {
                        let hidden = w.is_visible() && covered(hwnd);
                        set(w, hidden)
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
}
