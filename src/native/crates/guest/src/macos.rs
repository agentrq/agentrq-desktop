// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The generic synchronous permission callback omits WKSecurityOrigin.
//! Retain WebKit's decision block on the UI thread, as in the Tauri shell.
use super::child::{Queue, ask};
use agentrq_desktop_core::side_panel::platform_permissions::{security_origin_url, wk_media_ask};
use block2::Block;
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use objc2_foundation::NSString;
use std::{cell::RefCell, collections::HashMap};
use wry::WebViewExtMacOS;

/// Whether typing goes to this page: it, or a view inside it, is the window's
/// first responder.
pub fn holds_keyboard(view: &AnyObject) -> bool {
    // SAFETY: both selectors take no arguments and return a borrowed object or
    // nil. AppKit calls are made on the main thread, which owns every web view.
    unsafe {
        let window: *mut AnyObject = msg_send![view, window];
        let Some(window) = window.as_ref() else {
            return false;
        };
        let mut responder: *mut AnyObject = msg_send![window, firstResponder];
        while let Some(current) = responder.as_ref() {
            if std::ptr::eq(current, view) {
                return true;
            }
            responder = msg_send![current, nextResponder];
        }
    }
    false
}

// Restrict the local key monitor to this web view and its responder chain.
// The page gets no script bridge, including for private sign-in.
pub struct PageKeys(Retained<AnyObject>);
impl PageKeys {
    pub fn install(web: &wry::WebView, tx: std::sync::mpsc::Sender<super::Event>) -> Self {
        let view = objc2::rc::Weak::from_retained(&web.webview());
        // SAFETY: AppKit dispatches keyDown on the main thread and copies the
        // block. The token is retained until the child removes its monitor.
        unsafe {
            let handler = block2::RcBlock::new(move |event: *mut AnyObject| -> *mut AnyObject {
                let code: u16 = msg_send![event, keyCode];
                let flags: usize = msg_send![event, modifierFlags];
                if code == 97
                    && flags & (0x7 << 18) == 0
                    && let Some(view) = view.load()
                    && holds_keyboard(&view)
                {
                    // The receiver can disappear during window teardown.
                    let _ = tx.send(super::Event::Toolbar);
                    return std::ptr::null_mut();
                }
                event
            });
            Self(
                msg_send![objc2::class!(NSEvent), addLocalMonitorForEventsMatchingMask: 1usize << 10, handler: &*handler],
            )
        }
    }
}
impl Drop for PageKeys {
    fn drop(&mut self) {
        // SAFETY: token returned by addLocalMonitor above, removed exactly once.
        unsafe {
            let _: () = msg_send![objc2::class!(NSEvent), removeMonitor: &*self.0];
        }
    }
}

thread_local! {
    static VIEWS: RefCell<HashMap<usize, Queue>> = RefCell::new(HashMap::new());
}
type Handler = *mut Block<dyn Fn(isize)>;
// SAFETY: the delegate selector below takes self, _cmd, three objects,
// a pointer-sized media kind and the decision block, in that order.
type Capture = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
    isize,
    Handler,
);

/// # Safety
/// WebKit must invoke this on the main thread with the WKUIDelegate media
/// request ABI. The origin and decision block must live through the call.
// SAFETY: installed only for the matching delegate selector in watch.
unsafe extern "C-unwind" fn capture(
    _: *mut AnyObject,
    _: Sel,
    view: *mut AnyObject,
    origin: *mut AnyObject,
    _: *mut AnyObject,
    kind: isize,
    reply: Handler,
) {
    // SAFETY: these arguments belong to the WKUIDelegate call. Copy the escaping block.
    unsafe {
        let Some(reply) = reply.as_ref() else { return };
        let queue = VIEWS.with(|views| views.borrow().get(&(view as usize)).cloned());
        if origin.is_null() || queue.is_none() {
            reply.call((2,));
            return;
        }
        let scheme: Retained<NSString> = msg_send![origin, protocol];
        let host: Retained<NSString> = msg_send![origin, host];
        let port: isize = msg_send![origin, port];
        let url = security_origin_url(&scheme.to_string(), &host.to_string(), port);
        let block = reply.copy();
        ask(queue, &url, wk_media_ask(kind, &url), move |yes| {
            block.call((if yes { 1 } else { 2 },))
        });
    }
}
pub fn watch(web: &wry::WebView, pending: &Queue) {
    let view = web.webview();
    static INSTALL: std::sync::Once = std::sync::Once::new();
    // SAFETY: the selector and ABI match WKUIDelegate. Only side panel views are
    // registered. Requests from previews and already dropped views are denied.
    INSTALL.call_once(||unsafe{
        let delegate:*mut AnyObject=msg_send![&*view,UIDelegate];
        if let Some(delegate)=delegate.as_ref()
            && let Some(method)=delegate.class().instance_method(sel!(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:)){
                method.set_implementation(std::mem::transmute::<Capture,Imp>(capture));
        }
    });
    VIEWS.with(|views| {
        views
            .borrow_mut()
            .insert(Retained::as_ptr(&view) as usize, pending.clone())
    });
}
pub fn forget(web: &wry::WebView) {
    VIEWS.with(|views| {
        views
            .borrow_mut()
            .remove(&(Retained::as_ptr(&web.webview()) as usize))
    });
}

/// End the page now. AppKit and WebKit hold a removed view for some hundred
/// milliseconds, and until they let go its scripts, sockets and sound go on.
pub fn close(web: &wry::WebView) {
    let view = web.webview();
    // SAFETY: WebKit's own close takes no arguments and returns nothing. It is
    // not in the public headers, so a system without it only closes later.
    unsafe {
        if msg_send![&*view, respondsToSelector: sel!(_close)] {
            let _: () = msg_send![&*view, _close];
        }
    }
}

// Wry's synchronous cookie read spins the main run loop waiting for WebKit.
// GPUI is already handling a main-queue callback here. Return to the loop so
// the navigation and its cookie completion can both run.
pub fn cookies(web: &wry::WebView) -> std::sync::mpsc::Receiver<Vec<client::sign_in::Cookie>> {
    use objc2_foundation::{NSArray, NSHTTPCookie};
    use std::ptr::NonNull;
    use wry::cookie::{Cookie, SameSite, time::OffsetDateTime};
    let (tx, rx) = std::sync::mpsc::channel();
    // SAFETY: called on the main thread. WebKit copies this completion block
    // and supplies a valid array during the callback. Only owned values leave it.
    unsafe {
        let store = web.webview().configuration().websiteDataStore();
        store.httpCookieStore().getAllCookies(&block2::RcBlock::new(
            move |items: NonNull<NSArray<NSHTTPCookie>>| {
                let cookies = items
                    .as_ref()
                    .to_vec()
                    .into_iter()
                    .map(|item| {
                        let mut cookie =
                            Cookie::new(item.name().to_string(), item.value().to_string());
                        cookie.set_domain(item.domain().to_string());
                        cookie.set_path(item.path().to_string());
                        cookie.set_http_only(item.isHTTPOnly());
                        cookie.set_secure(item.isSecure());
                        if let Some(date) = item.expiresDate()
                            && let Ok(expiry) = OffsetDateTime::from_unix_timestamp(
                                date.timeIntervalSince1970() as i64,
                            )
                        {
                            cookie.set_expires(expiry);
                        }
                        if let Some(policy) = item.sameSitePolicy() {
                            cookie.set_same_site(
                                match policy.to_string().to_ascii_lowercase().as_str() {
                                    "strict" => SameSite::Strict,
                                    "lax" => SameSite::Lax,
                                    _ => SameSite::None,
                                },
                            );
                        }
                        cookie
                    })
                    .collect();
                // Cancellation drops the receiver while WebKit is reading.
                let _ = tx.send(cookies);
            },
        ));
    }
    rx
}
