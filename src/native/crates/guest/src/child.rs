// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Guest, policy};
use gpui::Window;
use std::{
    collections::VecDeque,
    path::Path,
    sync::mpsc::{self, Receiver, Sender},
};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

pub enum Event {
    Loading(String),
    Ready(String),
    Failed(String),
    Crashed,
    Find,
    Count(u64, u32),
    Open(String),
}
pub struct Question {
    pub origin: String,
    pub keys: Vec<String>,
    pub expires: std::time::Instant,
    pub reply: Box<dyn Fn(bool)>,
}
impl Question {
    pub fn answer(self, allow: bool) {
        (self.reply)(allow)
    }
}
pub struct Child {
    pub web: WebView,
    pub events: Receiver<Event>,
    pub send: Sender<Event>,
    pub pending: std::rc::Rc<std::cell::RefCell<VecDeque<Question>>>,
    #[cfg(target_os = "linux")]
    parent: gdkx11::X11Window,
    _context: WebContext,
}
impl Child {
    pub fn new(
        w: &Window,
        b: Rect,
        guest: &Guest,
        dir: &Path,
        profile: &str,
        url: &str,
    ) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        let (parent, handle) = super::linux::parent(w)?;
        #[cfg(not(target_os = "linux"))]
        let handle = w;
        let (send, events) = mpsc::channel();
        let pending = Default::default();
        let mut context = WebContext::new(Some(dir.to_owned()));
        let load = send.clone();
        let open = send.clone();
        let browser = matches!(guest, Guest::SidePanel(_));
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(b)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_clipboard(false)
            .with_focused(false)
            .with_navigation_handler(move |url| {
                if browser {
                    policy::web(&url)
                } else {
                    super::preview::allowed(&url)
                }
            })
            .with_new_window_req_handler(move |url, _| {
                if browser && policy::web(&url) {
                    let _ = open.send(Event::Open(url));
                }
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_on_page_load_handler(move |event, url| {
                let _ = load.send(match event {
                    PageLoadEvent::Started => Event::Loading(url),
                    PageLoadEvent::Finished => Event::Ready(url),
                });
            });
        #[cfg(target_os = "macos")]
        let builder = {
            use agentrq_desktop_core::side_panel::child::{GuestStore, guest_store};
            use wry::WebViewBuilderExtDarwin;
            let exit = send.clone();
            let builder = builder.with_on_web_content_process_terminate_handler(move || {
                let _ = exit.send(Event::Crashed);
            });
            let version = std::process::Command::new("/usr/bin/sw_vers")
                .arg("-productVersion")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(|s| s.trim().split('.').next()?.parse().ok())
                .unwrap_or(0);
            match guest_store(profile, version) {
                GuestStore::Named(id) if browser => builder.with_data_store_identifier(id),
                _ => builder.with_incognito(true),
            }
        };
        #[cfg(not(target_os = "macos"))]
        let _ = profile;
        let builder = match guest {
            Guest::SidePanel(_) => builder,
            Guest::Attachment(file) => file.configure(builder),
        };
        #[cfg(target_os = "linux")]
        let handle = &handle;
        let web = builder.build_as_child(handle).map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        super::linux::watch(&web, send.clone(), &pending, browser);
        web.load_url(url).map_err(|e| e.to_string())?;
        Ok(Self {
            web,
            events,
            send,
            pending,
            #[cfg(target_os = "linux")]
            parent,
            _context: context,
        })
    }
    pub fn return_focus(&self) {
        #[cfg(target_os = "linux")]
        gtk::glib::prelude::Cast::upcast_ref::<gtk::gdk::Window>(&self.parent).focus(0);
        #[cfg(not(target_os = "linux"))]
        let _ = self.web.focus_parent();
    }
    pub fn stop(&self) {
        #[cfg(target_os = "linux")]
        {
            use webkit2gtk::WebViewExt;
            use wry::WebViewExtUnix;
            self.web.webview().stop_loading();
        }
        #[cfg(not(target_os = "linux"))]
        let _ = self.web.evaluate_script("window.stop()");
    }
    pub fn dismiss(&self) {
        for q in self.pending.borrow_mut().drain(..) {
            q.answer(false)
        }
    }
}
impl Drop for Child {
    fn drop(&mut self) {
        self.dismiss()
    }
}
