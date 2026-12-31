// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gtk::{gdk, prelude::*};
use raw_window_handle::{HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use wry::WebViewExtUnix;

pub fn parent(w: &gpui::Window) -> Result<(gdkx11::X11Window, WindowHandle<'_>), String> {
    let raw = HasWindowHandle::window_handle(w).map_err(|e| e.to_string())?;
    let RawWindowHandle::Xcb(id) = raw.as_raw() else {
        return Err("Side panel requires X11 or XWayland".into());
    };
    if !gtk::is_initialized() {
        gdk::set_allowed_backends("x11");
        gtk::init().map_err(|e| e.to_string())?;
    }
    let display = gdk::Display::default()
        .and_then(|d| d.downcast::<gdkx11::X11Display>().ok())
        .ok_or("Missing X11 display")?;
    let xid = id.window.get().into();
    let parent = gdkx11::X11Window::foreign_new_for_display(&display, xid);
    // SAFETY: XCB and Xlib use the same server XID. Lifetime tied to the GPUI window.
    let handle =
        unsafe { WindowHandle::borrow_raw(RawWindowHandle::Xlib(XlibWindowHandle::new(xid))) };
    Ok((parent, handle))
}
pub fn pump() {
    for _ in 0..64 {
        if !gtk::events_pending() {
            break;
        }
        gtk::main_iteration_do(false);
    }
}

use super::child::{Event, Question};
use agentrq_desktop_core::side_panel::{
    permissions::{ANSWER_DEADLINE_MS, origin_of, permission_keys},
    platform_permissions::{NativeAsk, webkit_ask},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    time::{Duration, Instant},
};
use webkit2gtk::{
    FileChooserRequestExt, PermissionRequestExt, UserMediaPermissionRequest,
    UserMediaPermissionRequestExt, WebViewExt,
};

pub fn watch(
    web: &wry::WebView,
    tx: std::sync::mpsc::Sender<Event>,
    queue: &Rc<RefCell<VecDeque<Question>>>,
    browser: bool,
) {
    let view = web.webview();
    view.connect_button_press_event(|view, _| {
        if let Some(window) = view.window() {
            window.focus(0);
        }
        view.grab_focus();
        gtk::glib::Propagation::Proceed
    });
    let key = tx.clone();
    view.connect_key_press_event(move |_, e| {
        if browser
            && e.state().contains(gdk::ModifierType::CONTROL_MASK)
            && e.keyval() == gdk::keys::constants::f
        {
            let _ = key.send(Event::Find);
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    let failed = tx.clone();
    view.connect_load_failed(move |_, _, _, err| {
        if !err.matches(webkit2gtk::NetworkError::Cancelled)
            && err.kind::<webkit2gtk::PolicyError>().is_none()
        {
            let _ = failed.send(Event::Failed(err.message().into()));
            return true;
        }
        false
    });
    view.connect_web_process_terminated(move |_, _| {
        let _ = tx.send(Event::Crashed);
    });
    view.connect_run_file_chooser(|_, req| {
        req.cancel();
        true
    });
    let queue = Rc::downgrade(queue);
    let committed = Rc::new(RefCell::new(String::new()));
    let page = committed.clone();
    view.connect_load_changed(move |v, step| match step {
        webkit2gtk::LoadEvent::Started => page.borrow_mut().clear(),
        webkit2gtk::LoadEvent::Committed => {
            *page.borrow_mut() = v.uri().unwrap_or_default().to_string()
        }
        _ => {}
    });
    view.connect_permission_request(move |_, request| {
        let url = committed.borrow().clone();
        let origin = origin_of(&url);
        let media = request.downcast_ref::<UserMediaPermissionRequest>();
        let audio = media.is_some_and(|m| m.is_for_audio_device());
        let video = media.is_some_and(|m| m.is_for_video_device());
        let ask = webkit_ask(
            request.type_().name(),
            audio,
            video,
            media.is_some() && !audio && !video,
            &url,
        );
        if browser && super::policy::web(&url) && !origin.is_empty() {
            match (ask, queue.upgrade()) {
                (NativeAsk::Granted, _) => {
                    request.allow();
                    return true;
                }
                (NativeAsk::Request(ask), Some(queue)) if queue.borrow().len() < 8 => {
                    let keys = permission_keys(&ask.permission, Some(&ask.details));
                    let request = request.clone();
                    queue.borrow_mut().push_back(Question {
                        origin,
                        keys,
                        expires: Instant::now() + Duration::from_millis(ANSWER_DEADLINE_MS),
                        reply: Box::new(move |allow| {
                            if allow {
                                request.allow()
                            } else {
                                request.deny()
                            }
                        }),
                    });
                    return true;
                }
                _ => {}
            }
        }
        request.deny();
        true
    });
}
