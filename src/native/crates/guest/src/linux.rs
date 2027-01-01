// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gtk::{gdk, prelude::*};
use raw_window_handle::{HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle};
use wry::WebViewExtUnix;

fn init_x11() -> Result<(), String> {
    if !gtk::is_initialized() {
        gdk::set_allowed_backends("x11");
        gtk::init().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn local_file(uri: &str) -> Option<std::path::PathBuf> {
    let url = url::Url::parse(uri).ok()?;
    if url.scheme() != "file" || url.host_str().is_some() {
        return None;
    }
    url.to_file_path().ok()
}

/// GPUI reads text and images on X11. Ask for the file manager's URI list
/// explicitly so ordinary text that looks like a path stays text.
pub fn clipboard_files() -> Vec<std::path::PathBuf> {
    if std::env::var_os("DISPLAY").is_none() || init_x11().is_err() {
        return Vec::new();
    }
    gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD)
        .wait_for_uris()
        .iter()
        .filter_map(|uri| local_file(uri))
        .collect()
}

#[test]
fn clipboard_paths_must_be_local_file_uris() {
    assert_eq!(
        local_file("file:///tmp/a%20b").unwrap(),
        std::path::Path::new("/tmp/a b")
    );
    for uri in [
        "file://remote/f",
        "https://example.org/f",
        "/tmp/f",
        "relative",
    ] {
        assert_eq!(local_file(uri), None);
    }
}

pub fn parent(w: &impl HasWindowHandle) -> Result<(gdkx11::X11Window, WindowHandle<'_>), String> {
    let raw = HasWindowHandle::window_handle(w).map_err(|e| e.to_string())?;
    let RawWindowHandle::Xcb(id) = raw.as_raw() else {
        return Err("Side panel requires X11 or XWayland".into());
    };
    init_x11()?;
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
use agentrq_desktop_core::side_panel::platform_permissions::webkit_ask;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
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
        if e.keyval() == gdk::keys::constants::F6
            && !e.state().intersects(
                gdk::ModifierType::CONTROL_MASK
                    | gdk::ModifierType::MOD1_MASK
                    | gdk::ModifierType::SUPER_MASK,
            )
        {
            let _ = key.send(Event::Toolbar);
            return gtk::glib::Propagation::Stop;
        }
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
        let request = request.clone();
        super::child::ask(
            if browser { queue.upgrade() } else { None },
            &url,
            ask,
            move |allow| {
                if allow {
                    request.allow()
                } else {
                    request.deny()
                }
            },
        );
        true
    });
}

/// Run with a real X11 or XWayland display. The server sees only loopback
/// requests. Neither its page nor the preview is given a native IPC handler.
#[test]
fn isolated_engines() {
    use super::{Attachment, Guest, child::Child, policy};
    use raw_window_handle::XcbWindowHandle;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    if std::env::var_os("DISPLAY").is_none() {
        return;
    }
    gdk::set_allowed_backends("x11");
    gtk::init().unwrap();
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.show_all();
    let xid = window
        .window()
        .unwrap()
        .downcast::<gdkx11::X11Window>()
        .unwrap()
        .xid();
    // SAFETY: the parent outlives both children in this test.
    let parent = unsafe {
        WindowHandle::borrow_raw(RawWindowHandle::Xcb(XcbWindowHandle::new(
            (xid as u32).try_into().unwrap(),
        )))
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let root = std::env::temp_dir().join(format!(
        "guest-{}-{}",
        std::process::id(),
        listener.local_addr().unwrap().port()
    ));
    std::fs::create_dir(&root).unwrap();
    let secret = root.join("token");
    std::fs::write(&secret, "app-token").unwrap();
    let site = format!("http://{}/", listener.local_addr().unwrap());
    let html = format!(
        r#"<title>waiting</title><script>
    (async()=>{{
      let leak = !!(window.ipc || window.agentrq || window.__TAURI_INTERNALS__ || document.cookie || localStorage.token);
      try {{ await (await fetch('file://{}')).text(); leak=true }} catch {{}}
      // Editors and embeds draw in an `<iframe srcdoc>`, which must load.
      await new Promise(loaded => {{
        addEventListener('message', loaded)
        const frame = document.createElement('iframe')
        frame.srcdoc = '<script>parent.postMessage(1, "*")</' + 'script>'
        document.documentElement.append(frame)
      }})
      document.title = leak ? 'leak' : 'isolated';
    }})()</script>"#,
        secret.display()
    );
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            let n = stream.read(&mut buf).unwrap();
            assert!(
                !String::from_utf8_lossy(&buf[..n])
                    .to_lowercase()
                    .contains("authorization:")
            );
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",html.len(),html).unwrap();
        }
    });
    let wait = |child: &Child, title: &str| {
        let start = Instant::now();
        loop {
            pump();
            let current = child.web.webview().title().unwrap_or_default();
            if current.as_str() == title {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "waiting for {title}, got {current}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let open = |guest: Guest, id: &str, url: &str| {
        Child::new(
            &parent,
            wry::Rect {
                size: wry::dpi::PhysicalSize::new(320u32, 200u32).into(),
                ..Default::default()
            },
            &guest,
            None,
            &policy::storage(&root, id).unwrap(),
            id,
            url,
        )
        .unwrap()
    };
    let first = open(Guest::SidePanel(site.clone()), "alice", &site);
    wait(&first, "isolated");
    first.web.evaluate_script("document.cookie='at=private';localStorage.token='secret';if(document.cookie && localStorage.token)document.title='seeded'").unwrap();
    wait(&first, "seeded");
    let second = open(Guest::SidePanel(site.clone()), "bob", &site);
    wait(&second, "isolated");
    let file = Attachment::new(
        "test.html".into(),
        "text/html",
        b"<script>document.write('<title>leak</title>')</script><title>static</title>".to_vec(),
    );
    let preview = open(Guest::Attachment(file), "bob", super::preview::URL);
    wait(&preview, "static");
    // All panels use the same host. Even a regular panel already holding
    // the correct cookie name must be unable to complete a native attempt.
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let request =
        client::sign_in::start(&format!("http://{}", server.local_addr().unwrap())).unwrap();
    let url = request.url.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut login = crate::SignIn::new(request, move |result| tx.send(result).unwrap());
    assert!(matches!(login.poll(&first, Instant::now()), Some(Err(_))));
    assert!(rx.try_recv().is_err());
    let serve = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut buf = [0; 4096];
        let n = stream.read(&mut buf).unwrap();
        let headers = String::from_utf8_lossy(&buf[..n]).to_lowercase();
        assert!(!headers.contains("cookie:") && !headers.contains("authorization:"));
        let body = "<script>document.title=window.ipc||window.agentrq||localStorage.token?'leak':'signed'</script>";
        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\nSet-Cookie: at=verified; HttpOnly; Path=/\r\nSet-Cookie: rt=renew; HttpOnly; Path=/api/v1/auth/refresh\r\nSet-Cookie: dev=device; Path=/\r\nSet-Cookie: theme=red; Path=/\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    });
    let private = Child::new(
        &parent,
        wry::Rect {
            size: wry::dpi::PhysicalSize::new(320u32, 200u32).into(),
            ..Default::default()
        },
        &Guest::SidePanel(url.clone()),
        Some(&login),
        &policy::storage(&root, "alice").unwrap(),
        "alice",
        &url,
    )
    .unwrap();
    wait(&private, "signed");
    serve.join().unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    let outcome = loop {
        pump();
        if let Some(result) = login.poll(&private, Instant::now()) {
            break result;
        }
        assert!(Instant::now() < until, "missing sign-in cookies");
        std::thread::sleep(Duration::from_millis(10));
    };
    let store = private.private_path().to_owned();
    assert!(store.exists());
    drop(private);
    assert!(!store.exists());
    login.finish(outcome);
    let mut cookies = rx.recv().unwrap().unwrap();
    cookies.sort_by_key(|c| c.name().to_string());
    assert_eq!(
        cookies
            .iter()
            .map(|c| (c.name(), c.value()))
            .collect::<Vec<_>>(),
        [("at", "verified"), ("dev", "device"), ("rt", "renew")]
    );
    assert_eq!(cookies[2].path(), Some("/api/v1/auth/refresh"));
    let normal = first.web.cookies().unwrap();
    assert_eq!(normal.len(), 1);
    assert_eq!(normal[0].value(), "private");
    assert!(second.web.cookies().unwrap().is_empty());
    drop((preview, second, first));
    pump();
    let _ = std::fs::remove_dir_all(root);
}

/// GPUI cannot create a window when the graphics driver is absent.
pub fn startup_error(message: &str) {
    if gtk::init().is_ok() {
        let dialog = gtk::MessageDialog::new(
            None::<&gtk::Window>,
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Error,
            gtk::ButtonsType::Close,
            message,
        );
        dialog.run();
        dialog.close();
    }
}
