// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Observe the actual view and private store without retaining either.
use std::cell::RefCell;
thread_local! {
    static RELEASED: RefCell<Option<Box<dyn Fn() -> bool>>> = RefCell::new(None);
}

pub(super) fn track(web: &wry::WebView, temporary: Option<&super::sign_in::Temporary>) {
    let dir = temporary.map(|store| store.0.path().to_owned());
    if let Some(path) = &dir {
        assert!(path.is_dir());
        eprintln!("Private sign-in directory created");
    }
    #[cfg(target_os = "macos")]
    let gone = {
        use objc2::{
            msg_send,
            rc::{Retained, Weak},
            runtime::AnyObject,
        };
        use wry::WebViewExtMacOS;
        let view = web.webview();
        let weak = Weak::from_retained(&view);
        let store = dir.as_ref().map(|_| {
            // SAFETY: the live WKWebView owns a WKWebViewConfiguration.
            unsafe {
                let config: Retained<AnyObject> = msg_send![&*view, configuration];
                let data: Retained<AnyObject> = msg_send![&*config, websiteDataStore];
                let persistent: bool = msg_send![&*data, isPersistent];
                assert!(!persistent);
                Weak::from_retained(&data)
            }
        });
        move || weak.load().is_none() && store.as_ref().is_none_or(|s| s.load().is_none())
    };
    #[cfg(not(target_os = "macos"))]
    let gone = {
        let _ = web;
        || true
    };
    RELEASED.with(|check| {
        *check.borrow_mut() = Some(Box::new(move || {
            gone()
                && dir
                    .as_ref()
                    .is_none_or(|p| matches!(p.try_exists(), Ok(false)))
        }));
    });
}

pub fn released() -> bool {
    RELEASED.with(|check| check.borrow().as_ref().expect("guest was never created")())
}
