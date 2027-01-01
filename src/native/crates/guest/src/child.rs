// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Guest, policy};
use raw_window_handle::HasWindowHandle;
use std::{
    collections::VecDeque,
    path::Path,
    sync::mpsc::{self, Receiver, Sender},
};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

pub enum Event {
    Download(Option<std::path::PathBuf>),
    Loading(String),
    Ready(String),
    Failed(String),
    Crashed,
    Find,
    Toolbar,
    Count(u64, u32),
    Open(String),
}
pub struct Question {
    pub origin: String,
    pub keys: Vec<String>,
    pub expires: std::time::Instant,
    pub reply: Option<Box<dyn FnOnce(bool)>>,
}
impl Question {
    pub fn answer(mut self, allow: bool) {
        if let Some(reply) = self.reply.take() {
            reply(allow)
        }
    }
}
/// Refused when nobody answered: a view can go with its question open, and
/// WebKit on macOS ends the app when a completion handler is dropped unused.
impl Drop for Question {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            reply(false)
        }
    }
}
pub type Queue = std::rc::Rc<std::cell::RefCell<VecDeque<Question>>>;
use agentrq_desktop_core::side_panel::{
    permissions::{ANSWER_DEADLINE_MS, origin_of, permission_keys},
    platform_permissions::NativeAsk,
};

pub fn ask(queue: Option<Queue>, url: &str, ask: NativeAsk, reply: impl FnOnce(bool) + 'static) {
    use std::time::{Duration, Instant};
    let Some(queue) = queue.filter(|_| policy::web(url)) else {
        return reply(false);
    };
    match ask {
        NativeAsk::Granted => reply(true),
        NativeAsk::Request(req) | NativeAsk::MediaPart(req)
            if queue.borrow().len() < 8 && req.permission != "unknown" =>
        {
            queue.borrow_mut().push_back(Question {
                origin: origin_of(url),
                keys: permission_keys(&req.permission, Some(&req.details)),
                expires: Instant::now() + Duration::from_millis(ANSWER_DEADLINE_MS),
                reply: Some(Box::new(reply)),
            });
        }
        _ => reply(false),
    }
}
pub struct Child {
    #[cfg(target_os = "macos")]
    keys: super::macos::PageKeys,
    pub web: WebView,
    pub events: Receiver<Event>,
    pub send: Sender<Event>,
    pub pending: Queue,
    #[cfg(target_os = "linux")]
    parent: gdkx11::X11Window,
    _context: WebContext,
    // Last field so the OS releases the store before deletion.
    temporary: Option<super::sign_in::Temporary>,
}
impl Child {
    pub fn new(
        w: &impl HasWindowHandle,
        b: Rect,
        guest: &Guest,
        login: Option<&super::SignIn>,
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
        let temporary = if let Some(login) = login {
            login.check(std::time::Instant::now())?;
            if !matches!(guest, Guest::SidePanel(_)) || url != login.address() {
                return Err("Invalid sign-in request".into());
            }
            Some(super::sign_in::Temporary(
                tempfile::tempdir().map_err(|_| "Cannot create private sign-in store")?,
            ))
        } else {
            None
        };
        let store = temporary.as_ref().map_or(dir, |temp| temp.0.path());
        let mut context = WebContext::new(Some(store.to_owned()));
        // The engine may emit events during teardown. Failed sends mean
        // the panel is gone and no longer needs any callback results.
        let load = send.clone();
        let open = send.clone();
        let downloads = send.clone();
        let panel = matches!(guest, Guest::SidePanel(_));
        let browser = panel && login.is_none();
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(b)
            .with_devtools(false)
            .with_general_autofill_enabled(false)
            .with_clipboard(false)
            .with_focused(false)
            .with_navigation_handler(move |url| {
                if panel {
                    // The engine asks about frames too, and editors and embeds
                    // use these two. No page of the app's can be either.
                    policy::web(&url) || matches!(url.as_str(), "about:blank" | "about:srcdoc")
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
            .with_download_started_handler(move |url, path| {
                browser && policy::download(&url, path, dirs::download_dir().as_deref())
            })
            .with_download_completed_handler(move |_, path, ok| {
                if browser {
                    let _ = downloads.send(Event::Download(path.filter(|_| ok)));
                }
            })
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
            let builder = builder
                .with_permission_handler(|_| wry::PermissionResponse::Deny)
                .with_on_web_content_process_terminate_handler(move || {
                    let _ = exit.send(Event::Crashed);
                });
            let version = objc2_foundation::NSProcessInfo::processInfo()
                .operatingSystemVersion()
                .majorVersion;
            match guest_store(profile, version) {
                GuestStore::Named(id) if browser => builder.with_data_store_identifier(id),
                _ => builder.with_incognito(true),
            }
        };
        #[cfg(not(target_os = "macos"))]
        let _ = profile;
        let builder = match guest {
            Guest::SidePanel(_) if login.is_some() => builder
                .with_incognito(true)
                .with_permission_handler(|_| wry::PermissionResponse::Deny),
            Guest::SidePanel(_) => builder,
            Guest::Attachment(file) => file.configure(builder),
        };
        #[cfg(target_os = "linux")]
        let handle = &handle;
        let web = builder.build_as_child(handle).map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        super::linux::watch(&web, send.clone(), &pending, browser);
        #[cfg(target_os = "windows")]
        super::windows::watch(&web, send.clone(), &pending, browser)?;
        #[cfg(target_os = "macos")]
        {
            super::macos::watch_loads(&web, send.clone());
            if browser {
                super::macos::watch(&web, &pending);
            }
        }
        #[cfg(feature = "preview")]
        if std::env::var_os("AGENTRQ_PREVIEW_SMOKE_DIR").is_some() {
            super::smoke::track(&web, temporary.as_ref());
        }
        #[cfg(target_os = "macos")]
        let keys = {
            let restored =
                browser && matches!(guest, Guest::SidePanel(initial) if !initial.is_empty());
            let keys = super::macos::PageKeys::install(&web, send.clone(), restored);
            keys.check_focus(&web);
            keys
        };
        web.load_url(url).map_err(|e| e.to_string())?;
        Ok(Self {
            #[cfg(target_os = "macos")]
            keys,
            web,
            events,
            send,
            pending,
            #[cfg(target_os = "linux")]
            parent,
            _context: context,
            temporary,
        })
    }
    #[cfg(all(test, target_os = "linux"))]
    pub fn private_path(&self) -> &Path {
        self.temporary.as_ref().unwrap().0.path()
    }
    pub fn is_sign_in(&self) -> bool {
        self.temporary.is_some()
    }
    pub fn focus_page(&self) -> bool {
        #[cfg(target_os = "macos")]
        self.keys.allow_focus();
        self.web.focus().is_ok()
    }
    #[cfg(target_os = "macos")]
    pub fn check_focus(&self) {
        self.keys.check_focus(&self.web);
    }
    pub fn return_focus(&self) {
        #[cfg(target_os = "linux")]
        gtk::glib::prelude::Cast::upcast_ref::<gtk::gdk::Window>(&self.parent).focus(0);
        #[cfg(not(target_os = "linux"))]
        // The parent may already be closing when focus is returned.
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
        // An unloaded document needs no stop script.
        let _ = self.web.evaluate_script("window.stop()");
    }
    pub fn dismiss(&self) {
        dismiss_pending(&self.pending);
    }
}
// A denial may synchronously call back into the queue. Release the borrow
// before dropping the questions, whose Drop answers each one exactly once.
fn dismiss_pending(queue: &Queue) {
    let pending = std::mem::take(&mut *queue.borrow_mut());
    drop(pending);
}

#[test]
fn denial_can_reenter_the_permission_queue() {
    use agentrq_desktop_core::side_panel::platform_permissions::wk_media_ask;
    let queue = Queue::default();
    let weak = std::rc::Rc::downgrade(&queue);
    let (send, events) = mpsc::channel();
    let url = "https://site.test/";
    ask(
        Some(queue.clone()),
        url,
        wk_media_ask(0, url),
        move |allow| {
            assert!(weak.upgrade().unwrap().borrow().is_empty());
            send.send(allow).unwrap();
        },
    );
    dismiss_pending(&queue);
    assert_eq!(events.try_iter().collect::<Vec<_>>(), [false]);
}

impl Drop for Child {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        {
            // Give up first responder while the view is still attached. Removing
            // a focused WKWebView can otherwise leave its document running.
            self.return_focus();
            // Continue to detach and close even if hiding fails.
            let _ = self.web.set_visible(false);
            super::macos::forget(&self.web);
            super::macos::close(&self.web);
        }
        self.dismiss()
    }
}

#[test]
fn platform_requests_are_bound_to_live_origins() {
    use agentrq_desktop_core::side_panel::platform_permissions::{webview2_ask, wk_media_ask};
    let queue = Queue::default();
    let url = "https://site.test/request";
    let (send, events) = mpsc::channel();
    let answer = || {
        let send = send.clone();
        move |allowed| send.send(allowed).unwrap()
    };
    ask(None, url, NativeAsk::Granted, answer());
    ask(
        Some(queue.clone()),
        "file:///secret",
        NativeAsk::Granted,
        answer(),
    );
    ask(Some(queue.clone()), url, NativeAsk::Refused, answer());
    ask(Some(queue.clone()), url, NativeAsk::Granted, answer());
    assert_eq!(
        events.try_iter().collect::<Vec<_>>(),
        [false, false, false, true]
    );
    // A question nobody answers is refused: WebKit on macOS ends the app when
    // a completion handler is dropped unused.
    ask(Some(queue.clone()), url, wk_media_ask(0, url), answer());
    queue.borrow_mut().clear();
    assert_eq!(events.try_iter().collect::<Vec<_>>(), [false]);
    for native in [webview2_ask(2, url), wk_media_ask(0, url)] {
        ask(Some(queue.clone()), url, native, answer());
        let q = queue.borrow_mut().pop_front().unwrap();
        assert_eq!(q.origin, "https://site.test");
        assert_eq!(q.keys, ["camera"]);
        q.answer(false);
        assert!(!events.try_recv().unwrap());
    }
}
