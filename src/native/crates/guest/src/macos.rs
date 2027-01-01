// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The generic synchronous permission callback omits WKSecurityOrigin.
//! Retain WebKit's decision block on the UI thread, as in the Tauri shell.
use super::child::{Event, Queue, ask};
use agentrq_desktop_core::side_panel::platform_permissions::{security_origin_url, wk_media_ask};
use block2::Block;
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use objc2_foundation::{NSPoint, NSString};
use std::{cell::Cell, rc::Rc};
use std::{cell::RefCell, collections::HashMap, sync::mpsc::Sender};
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
pub struct PageKeys {
    token: Retained<AnyObject>,
    awaiting_click: Rc<Cell<bool>>,
}

// A restored document can autofocus an input after attachment, including
// after its load callback. Check again before AppKit routes the first key.
fn keep_app_focus(view: &AnyObject) {
    if holds_keyboard(view) {
        // SAFETY: Wry attaches a child directly to the native host view.
        // The borrowed objects belong to this window on the main thread.
        unsafe {
            let parent: *mut AnyObject = msg_send![view, superview];
            let window: *mut AnyObject = msg_send![view, window];
            if !parent.is_null() && !window.is_null() {
                let _: bool = msg_send![window, makeFirstResponder: parent];
            }
        }
    }
}

fn clicked_page(view: &AnyObject, event: *mut AnyObject) -> bool {
    // SAFETY: leftMouseDown supplies window coordinates. NSView hitTest:
    // expects coordinates in the superview and includes nested page views.
    unsafe {
        let window: *mut AnyObject = msg_send![view, window];
        let source: *mut AnyObject = msg_send![event, window];
        let parent: *mut AnyObject = msg_send![view, superview];
        if window.is_null() || window != source || parent.is_null() {
            return false;
        }
        let location: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint =
            msg_send![parent, convertPoint: location, fromView: std::ptr::null_mut::<AnyObject>()];
        let hit: *mut AnyObject = msg_send![view, hitTest: point];
        !hit.is_null()
    }
}

impl PageKeys {
    pub fn allow_focus(&self) {
        self.awaiting_click.set(false);
    }

    pub fn check_focus(&self, web: &wry::WebView) {
        if self.awaiting_click.get() {
            keep_app_focus(&web.webview());
        }
    }

    pub fn install(
        web: &wry::WebView,
        tx: std::sync::mpsc::Sender<super::Event>,
        restored: bool,
    ) -> Self {
        let awaiting_click = Rc::new(Cell::new(restored));
        let guard = awaiting_click.clone();
        let view = objc2::rc::Weak::from_retained(&web.webview());
        // SAFETY: AppKit dispatches mouse and key events on the main thread and copies the
        // block. The token is retained until the child removes its monitor.
        unsafe {
            let handler = block2::RcBlock::new(move |event: *mut AnyObject| -> *mut AnyObject {
                let Some(view) = view.load() else {
                    return event;
                };
                let kind: usize = msg_send![event, type];
                if kind == 1 {
                    if guard.get() && clicked_page(&view, event) {
                        guard.set(false);
                    }
                    return event;
                }
                if guard.get() {
                    keep_app_focus(&view);
                    return event;
                }
                let code: u16 = msg_send![event, keyCode];
                let flags: usize = msg_send![event, modifierFlags];
                if code == 97 && flags & (0x7 << 18) == 0 && holds_keyboard(&view) {
                    // The receiver can disappear during window teardown.
                    let _ = tx.send(super::Event::Toolbar);
                    return std::ptr::null_mut();
                }
                event
            });
            let mask = (1usize << 1) | (1usize << 10); // leftMouseDown, keyDown
            Self {
                token: msg_send![objc2::class!(NSEvent), addLocalMonitorForEventsMatchingMask: mask, handler: &*handler],
                awaiting_click,
            }
        }
    }
}
impl Drop for PageKeys {
    fn drop(&mut self) {
        // SAFETY: token returned by addLocalMonitor above, removed exactly once.
        unsafe {
            let _: () = msg_send![objc2::class!(NSEvent), removeMonitor: &*self.token];
        }
    }
}

thread_local! {
    static VIEWS: RefCell<HashMap<usize, Queue>> = RefCell::new(HashMap::new());
    static LOADS: RefCell<HashMap<usize, Sender<Event>>> = RefCell::new(HashMap::new());
}

// Wry reports only loads that succeed. Without these two delegate methods an
// unreachable address stays blank, and a restored one loads forever.
// SAFETY: both delegate selectors below take self, _cmd and three objects.
type Fail = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
);

/// A stopped load, or one the app's own policy refused or turned into a
/// download, is not a failure to show.
fn failed(domain: &str, code: isize) -> bool {
    !matches!(
        (domain, code),
        ("NSURLErrorDomain", -999) | ("WebKitErrorDomain", 102)
    )
}

/// # Safety
/// WebKit must invoke this on the main thread with the WKNavigationDelegate
/// failure ABI. The view and error must live through the call.
// SAFETY: installed only for the matching delegate selectors in watch_loads.
unsafe extern "C-unwind" fn fail(
    _: *mut AnyObject,
    _: Sel,
    view: *mut AnyObject,
    _: *mut AnyObject,
    error: *mut AnyObject,
) {
    // SAFETY: NSError's accessors take no arguments, and none of these three
    // returns null. The key's value, when present, is an NSURL.
    unsafe {
        let Some(error) = error.as_ref() else { return };
        let domain: Retained<NSString> = msg_send![error, domain];
        let code: isize = msg_send![error, code];
        if failed(&domain.to_string(), code) {
            let reason: Retained<NSString> = msg_send![error, localizedDescription];
            let info: Retained<AnyObject> = msg_send![error, userInfo];
            let key = NSString::from_str("NSErrorFailingURLKey");
            let address: Option<Retained<AnyObject>> = msg_send![&*info, objectForKey: &*key];
            let address: Option<Retained<NSString>> =
                address.and_then(|url| msg_send![&*url, absoluteString]);
            LOADS.with(|loads| {
                if let Some(send) = loads.borrow().get(&(view as usize)) {
                    // WebKit announces a page only once it arrives, so name the
                    // one that did not.
                    if let Some(address) = address {
                        let _ = send.send(Event::Loading(address.to_string()));
                    }
                    let _ = send.send(Event::Failed(reason.to_string()));
                }
            });
        }
    }
}

/// Report this page's failed loads.
pub fn watch_loads(web: &wry::WebView, send: Sender<Event>) {
    let view = web.webview();
    LOADS.with(|loads| {
        loads
            .borrow_mut()
            .insert(Retained::as_ptr(&view) as usize, send)
    });
    // SAFETY: called on the main thread. The methods match the delegate ABI and
    // are added once to Wry's own class, which has neither. WebKit looks up what
    // a delegate answers when it is set, so set the same one again.
    unsafe {
        let delegate: Option<Retained<AnyObject>> = msg_send![&*view, navigationDelegate];
        let Some(delegate) = delegate else { return };
        for name in [
            sel!(webView:didFailProvisionalNavigation:withError:),
            sel!(webView:didFailNavigation:withError:),
        ] {
            objc2::ffi::class_addMethod(
                std::ptr::from_ref(delegate.class()).cast_mut(),
                name,
                std::mem::transmute::<Fail, Imp>(fail),
                c"v@:@@@".as_ptr(),
            );
        }
        let none: Option<&AnyObject> = None;
        let _: () = msg_send![&*view, setNavigationDelegate: none];
        let _: () = msg_send![&*view, setNavigationDelegate: &*delegate];
    }
}

#[test]
fn only_real_load_failures_are_shown() {
    assert!(failed("NSURLErrorDomain", -1004));
    assert!(failed("NSURLErrorDomain", -1003));
    assert!(failed("WebKitErrorDomain", 101));
    assert!(!failed("NSURLErrorDomain", -999));
    assert!(!failed("WebKitErrorDomain", 102));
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
    let view = Retained::as_ptr(&web.webview()) as usize;
    VIEWS.with(|views| views.borrow_mut().remove(&view));
    LOADS.with(|loads| loads.borrow_mut().remove(&view));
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
