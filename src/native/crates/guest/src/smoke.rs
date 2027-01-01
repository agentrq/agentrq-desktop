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
        use objc2::rc::Weak;
        use wry::WebViewExtMacOS;
        let view = web.webview();
        navigation_errors(&view);
        let weak = Weak::from_retained(&view);
        let store = dir.as_ref().map(|_| {
            // SAFETY: the live WKWebView owns a WKWebViewConfiguration.
            unsafe {
                let data = view.configuration().websiteDataStore();
                assert!(!data.isPersistent());
                eprintln!("Private WebKit store verified");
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

/// Check the weak view reference and the temporary sign-in directory.
pub fn released() -> bool {
    RELEASED.with(|check| check.borrow().as_ref().expect("guest was never created")())
}

// Wry reports commits and finishes on macOS, but omits both failure
// callbacks. Add them only in the isolated Preview smoke process.
#[cfg(target_os = "macos")]
fn navigation_errors(view: &objc2::runtime::AnyObject) {
    use objc2::{
        ffi::class_addMethod,
        msg_send,
        rc::Retained,
        runtime::{AnyObject, Imp, Sel},
        sel,
    };
    // SAFETY: both delegate selectors pass self, _cmd, view, navigation and error.
    type Failure =
        unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, *mut AnyObject, &AnyObject);
    /// # Safety
    /// WebKit must supply live delegate, view and error objects for this call.
    // SAFETY: registered only for the two failure selectors below.
    unsafe extern "C-unwind" fn failed(
        _: &AnyObject,
        _: Sel,
        _: &AnyObject,
        _: *mut AnyObject,
        error: &AnyObject,
    ) {
        // SAFETY: WKNavigationDelegate supplies a non-null NSError.
        unsafe {
            let code: isize = msg_send![error, code];
            let reason: Retained<objc2_foundation::NSString> =
                msg_send![error, localizedDescription];
            eprintln!("Navigation failed ({code}): {reason}");
        }
    }
    static INSTALL: std::sync::Once = std::sync::Once::new();
    // SAFETY: both optional selectors have the same void, three-object ABI.
    // Reassign the first delegate so WebKit refreshes its cached selectors.
    INSTALL.call_once(|| unsafe {
        let delegate: Retained<AnyObject> = msg_send![view, navigationDelegate];
        for selector in [
            sel!(webView:didFailProvisionalNavigation:withError:),
            sel!(webView:didFailNavigation:withError:),
        ] {
            class_addMethod(
                std::ptr::from_ref(delegate.class()).cast_mut(),
                selector,
                std::mem::transmute::<Failure, Imp>(failed),
                c"v@:@@@".as_ptr(),
            );
        }
        let _: () = msg_send![view, setNavigationDelegate: std::ptr::null::<AnyObject>()];
        let _: () = msg_send![view, setNavigationDelegate: &*delegate];
    });
}
