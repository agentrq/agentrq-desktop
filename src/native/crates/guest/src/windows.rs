// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Keep the engine deferral alive until the user answers or the page goes away.
use super::child::{Event, Queue, ask};
use agentrq_desktop_core::side_panel::platform_permissions::webview2_ask;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler,
};
use wry::WebViewExtWindows;

// Leave application and system chords alone. Shift reverses F6 navigation.
fn modified() -> bool {
    // SAFETY: user32 accepts a virtual-key INT by value and returns SHORT.
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn GetKeyState(key: i32) -> i16;
    }
    // Read Ctrl, Alt and both system keys from this UI thread's queue.
    [0x11, 0x12, 0x5b, 0x5c]
        .iter()
        .any(|&key| GetKeyState(key) < 0)
}

pub fn watch(
    web: &wry::WebView,
    send: std::sync::mpsc::Sender<Event>,
    pending: &Queue,
    browser: bool,
) -> Result<(), String> {
    let core = web.webview();
    let queue = std::rc::Rc::downgrade(pending);
    let mut token = 0;
    // The webview owns these handlers. A send fails only after its receiver
    // has gone away, so a late callback needs no retry.
    let keys = send.clone();
    let accelerator = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut key = 0;
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
        // SAFETY: live callback arguments, with writable key and kind outputs.
        unsafe {
            args.VirtualKey(&mut key)?;
            args.KeyEventKind(&mut kind)?;
        }
        if key == 0x75 && kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && !modified() {
            // SAFETY: the key event is still being dispatched on the UI thread.
            unsafe { args.SetHandled(true)? };
            let _ = keys.send(Event::Toolbar);
        }
        Ok(())
    }));
    let exit = send.clone();
    let failed = ProcessFailedEventHandler::create(Box::new(move |_, _| {
        let _ = exit.send(Event::Crashed);
        Ok(())
    }));
    let navigation = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut success = Default::default();
        // SAFETY: the callback supplies live arguments and both outputs are local.
        unsafe { args.IsSuccess(&mut success)? };
        if !success.as_bool() {
            let mut status = Default::default();
            // SAFETY: the same event is live through this call.
            unsafe { args.WebErrorStatus(&mut status)? };
            if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                let _ = send.send(Event::Failed(format!("Navigation failed ({})", status.0)));
            }
        }
        Ok(())
    }));
    // SAFETY: on the controller's UI thread, the interfaces retain each
    // registered handler and write its registration token before returning.
    unsafe {
        web.controller()
            .add_AcceleratorKeyPressed(&accelerator, &mut token)
            .map_err(|e| e.to_string())?;
        core.add_ProcessFailed(&failed, &mut token)
            .map_err(|e| e.to_string())?;
        core.add_NavigationCompleted(&navigation, &mut token)
            .map_err(|e| e.to_string())?;
    }
    if browser {
        let permission = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = Default::default();
            let mut uri = Default::default();
            // SAFETY: the request is live on its UI thread. Uri writes an
            // owned string, consumed once before requesting the deferral.
            let (url, deferral) = unsafe {
                args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                args.PermissionKind(&mut kind)?;
                args.Uri(&mut uri)?;
                (webview2_com::take_pwstr(uri), args.GetDeferral()?)
            };
            ask(
                queue.upgrade(),
                &url,
                webview2_ask(kind.0, &url),
                move |grant| {
                    // SAFETY: the one-shot reply owns both COM references on the
                    // UI thread. Failed grants leave DENY in place. Complete once
                    // even then, with no retry if the engine has closed.
                    unsafe {
                        if grant {
                            let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                        }
                        let _ = deferral.Complete();
                    }
                },
            );
            Ok(())
        }));
        // SAFETY: same UI-thread registration and writable token as above.
        unsafe { core.add_PermissionRequested(&permission, &mut token) }
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
