// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The generic synchronous permission callback omits WKSecurityOrigin.
//! Retain WebKit's decision block on the UI thread, as in the Tauri shell.
use super::child::{Queue, ask};
use agentrq_desktop_core::side_panel::platform_permissions::{security_origin_url, wk_media_ask};
use block2::Block;
use objc2::{
    Message, msg_send,
    rc::Retained,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use objc2_foundation::NSString;
use std::{cell::RefCell, collections::HashMap};
use wry::WebViewExtMacOS;

thread_local! {
    static VIEWS:RefCell<HashMap<usize,Queue>>=RefCell::new(HashMap::new());
}
type Handler = *mut Block<dyn Fn(isize)>;
type Capture = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
    *mut AnyObject,
    isize,
    Handler,
);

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
