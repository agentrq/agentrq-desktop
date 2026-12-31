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
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyState(key: i32) -> i16;
    }
    // SAFETY: read Ctrl, Alt and both system keys from this UI thread's queue.
    [0x11, 0x12, 0x5b, 0x5c]
        .iter()
        .any(|&key| unsafe { GetKeyState(key) < 0 })
}

pub fn watch(
    web: &wry::WebView,
    send: std::sync::mpsc::Sender<Event>,
    pending: &Queue,
    browser: bool,
) -> Result<(), String> {
    let core = web.webview();
    let queue = std::rc::Rc::downgrade(pending);
    // SAFETY: COM callbacks and deferrals are created, settled and released on the UI thread.
    unsafe {
        let mut token = 0;
        let keys = send.clone();
        web.controller()
            .add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut key = 0;
                        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                        args.VirtualKey(&mut key)?;
                        args.KeyEventKind(&mut kind)?;
                        if key == 0x75
                            && kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                            && !modified()
                        {
                            args.SetHandled(true)?;
                            let _ = keys.send(Event::Toolbar);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|e| e.to_string())?;
        let exit = send.clone();
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                let _ = exit.send(Event::Crashed);
                Ok(())
            })),
            &mut token,
        )
        .map_err(|e| e.to_string())?;
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut success = Default::default();
                    args.IsSuccess(&mut success)?;
                    if !success.as_bool() {
                        let mut status = Default::default();
                        args.WebErrorStatus(&mut status)?;
                        if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                            let _ = send
                                .send(Event::Failed(format!("Navigation failed ({})", status.0)));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )
        .map_err(|e| e.to_string())?;
        if browser {
            core.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                        let mut kind = Default::default();
                        let mut uri = Default::default();
                        args.PermissionKind(&mut kind)?;
                        args.Uri(&mut uri)?;
                        let url = webview2_com::take_pwstr(uri);
                        let deferral = args.GetDeferral()?;
                        ask(
                            queue.upgrade(),
                            &url,
                            webview2_ask(kind.0, &url),
                            move |grant| {
                                if grant {
                                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                                }
                                let _ = deferral.Complete();
                            },
                        );
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
