// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! System child views for the side panel and attachment preview.
use gpui::Application;
#[cfg(target_os = "linux")]
use gpui::{GraphicalEnvironment, WindowingRequest};
/// Select XWayland before creating any windows. Never change process environment.
pub fn application(app: Application) -> Application {
    #[cfg(target_os = "linux")]
    {
        let mut env = GraphicalEnvironment::detect();
        if env.x11_display.as_ref().is_some_and(|s| !s.is_empty()) {
            env.wayland_display = None;
            return app.with_windowing(WindowingRequest::Windowed(env));
        }
    }
    app
}

mod child;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(feature = "preview")]
pub mod smoke;
#[cfg(target_os = "linux")]
pub use linux::{clipboard_files, startup_error};
#[cfg(target_os = "macos")]
mod macos;

/// Called on the UI thread once the inactive profile has been forgotten.
#[cfg(target_os = "macos")]
pub fn forget_profile(id: &str) {
    use agentrq_desktop_core::side_panel::child::{GuestStore, guest_store};
    use wry::WebViewExtDarwin;
    let version = objc2_foundation::NSProcessInfo::processInfo()
        .operatingSystemVersion()
        .majorVersion;
    if let GuestStore::Named(uuid) = guest_store(id, version) {
        wry::WebView::remove_data_store(&uuid, |result| {
            if let Err(error) = result {
                eprintln!("Could not clear the profile’s browser data: {error}");
            }
        });
    }
}
mod policy;
mod preview;
mod sign_in;
pub use sign_in::{CANCELLED, NO_ACCOUNT, Outcome, SIGNUPS_OFF, SignIn};
mod file_bar;
mod toolbar;
pub use file_bar::FileBar;
pub use toolbar::resize_grip;
#[cfg(target_os = "windows")]
mod windows;
use agentrq_desktop_core::side_panel::{
    find,
    permission_store::{PermissionDecision, PermissionStore},
    permissions::origin_of,
};
use child::{Child, Event};
use gpui::{prelude::*, *};
pub use preview::Attachment;
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use ui::controls::input::Field;
use wry::Rect;

/// Content accepted by the two embedded viewers.
pub enum Guest {
    /// An address to open in the profile browser.
    SidePanel(String),
    /// An in-memory file to display in isolation.
    Attachment(Attachment),
}
/// Sent once when the panel releases its child.
pub struct Closed;
/// Original file name and bytes requested for saving.
pub struct Download(pub String, pub std::sync::Arc<[u8]>);
impl EventEmitter<Download> for Panel {}
impl EventEmitter<Closed> for Panel {}
/// Browser state the owning window may persist.
pub enum BrowserChange {
    /// Preferred side width and full-window mode.
    Layout(Option<f32>, bool),
    /// A restorable destination without private sign-in state.
    Loaded(String),
}
impl EventEmitter<BrowserChange> for Panel {}

/// Persist only ordinary web destinations. A redirect may contain a temporary credential.
pub fn restorable_page(page: &str) -> bool {
    policy::web_url(page).is_some_and(|u| can_restore(&u))
}

fn can_restore(u: &url::Url) -> bool {
    u.fragment().is_none()
        && !u.query_pairs().any(|(k, _)| {
            let key = k.to_ascii_lowercase();
            [
                "token",
                "code",
                "password",
                "secret",
                "signature",
                "state",
                "key",
                "auth",
            ]
            .iter()
            .any(|name| key.contains(name))
        })
}
#[cfg(test)]
mod browser_tests {
    use super::restorable_page;
    #[test]
    fn browser_restore_excludes_private_urls() {
        assert!(restorable_page("https://host.test/docs?page=2"));
        for page in [
            "file:///tmp/test",
            "https://host.test/?access_token=x",
            "https://host.test/?CODE=x",
            "https://host.test/#token",
            "https://me:abc@host.test/",
        ] {
            assert!(!restorable_page(page));
        }
    }
}

/// Outer padding and the space reserved between adjacent desktop cards.
pub const CARD_GAP: f32 = 16.;

/// Vertical space shared by the page and the embedded card.
#[derive(Clone, Copy, PartialEq)]
pub struct CardInsets {
    /// Space above the panel.
    pub top: f32,
    /// Space below the panel.
    pub bottom: f32,
}

impl CardInsets {
    /// Align panel edges with the adjacent native card. Under a title bar the
    /// app draws itself, both start right where the bar ends.
    pub const fn new(compact: bool, title_bar: bool) -> Self {
        // Compact windows reserve the floating menu below the whole row.
        let bottom = if compact { 0. } else { CARD_GAP };
        Self {
            top: if title_bar { 0. } else { bottom },
            bottom,
        }
    }
}

/// One panel per owning window. Closing drops the engine even if someone still holds the entity.
pub struct Panel {
    /// Whether an attachment save is pending.
    pub downloading: bool,
    guest: Guest,
    profile: String,
    dir: PathBuf,
    dark: bool,
    child: Option<Child>,
    login: Option<SignIn>,
    bounds: Rc<Cell<Option<Rect>>>,
    last: Option<Rect>,
    address: Entity<Field>,
    query: Entity<Field>,
    url: String,
    loading: bool,
    presented: bool,
    error: Option<String>,
    closed: bool,
    visible: bool,
    permissions: bool,
    store: Arc<PermissionStore>,
    prompt: Option<child::Question>,
    search: find::FindSession,
    finding: bool,
    found: find::Found,
    generation: u64,
    width: Option<f32>,
    /// Whether the panel occupies the full available width.
    pub full: bool,
    covered: bool,
    focus: FocusHandle,
    close_focus: FocusHandle,
    inset: f32,
    card: CardInsets,
    // Initial pointer x plus panel width, so grabbing anywhere in the gap works.
    drag_origin: Option<f32>,
    invalid: bool,
    next_history: Instant,
    back: bool,
    forward: bool,
}
impl Panel {
    /// Create a browser or attachment panel scoped to one profile.
    pub fn new(
        guest: Guest,
        root: PathBuf,
        profile: String,
        dark: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::build(guest, None, root, profile, dark, w, cx)
    }
    /// The native sign-in screen is the only caller that can provision a reply.
    pub fn sign_in(login: SignIn, dark: bool, w: &Window, cx: &mut Context<Self>) -> Self {
        let guest = Guest::SidePanel(login.address().to_owned());
        Self::build(
            guest,
            Some(login),
            PathBuf::new(),
            "signin".into(),
            dark,
            w,
            cx,
        )
    }
    fn build(
        guest: Guest,
        login: Option<SignIn>,
        root: PathBuf,
        profile: String,
        dark: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let signing_in = login.is_some();
        let full = signing_in || matches!(guest, Guest::Attachment(_));
        let url = match &guest {
            Guest::SidePanel(url) if signing_in => url.clone(),
            Guest::SidePanel(url) => policy::address(url).unwrap_or_default(),
            Guest::Attachment(_) => preview::URL.into(),
        };
        let dir = policy::storage(&root, &profile);
        let store = Arc::new(PermissionStore::new(&root, &profile));
        let address = cx.new(|cx| Field::toolbar("Search or enter an address", dark, cx));
        address.update(cx, |field, cx| field.set_text(url.clone(), cx));
        let query = cx.new(|cx| Field::toolbar("Find in page", dark, cx));
        cx.observe(&query, |this, _, cx| {
            if this.finding {
                this.find(true, true, cx)
            }
        })
        .detach();
        let load = store.clone();
        cx.spawn_in(w, async move |this, cx| {
            if !signing_in {
                cx.background_executor()
                    .spawn(async move { load.load() })
                    .await;
                // X11 already delivers frame callbacks. Pump GTK on that
                // clock without invalidating the window or waking a timer
                // thread. Sign-in deadlines must also run while hidden.
                #[cfg(target_os = "linux")]
                {
                    // The window can close while its permission store loads.
                    let _ = this.update_in(cx, |panel, w, cx| panel.frame(w, cx));
                    return;
                }
            }
            // Other platforms drive the child from their own event loops.
            // Keep transient work responsive, back off for a settled page.
            let mut delay = Duration::from_millis(16);
            loop {
                cx.background_executor().timer(delay).await;
                let Ok(Some(next)) = this.update_in(cx, |panel, w, cx| {
                    panel.tick(w, cx);
                    panel.poll_delay()
                }) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        Self {
            downloading: false,
            guest,
            profile,
            closed: dir.is_none(),
            dir: dir.unwrap_or_default(),
            store,
            dark,
            child: None,
            login,
            bounds: Default::default(),
            last: None,
            permissions: false,
            address,
            query,
            url,
            loading: false,
            presented: false,
            error: None,
            visible: false,
            prompt: None,
            search: Default::default(),
            finding: false,
            found: Default::default(),
            generation: 0,
            width: None,
            full,
            covered: false,
            focus: cx.focus_handle(),
            close_focus: cx.focus_handle().tab_stop(true),
            inset: 0.,
            card: CardInsets::new(false, false),
            drag_origin: None,
            invalid: false,
            next_history: Instant::now(),
            back: false,
            forward: false,
        }
    }
    #[cfg(feature = "preview")]
    /// Check loading and visibility in the preview smoke test.
    pub fn smoke_ready(&self, visible: bool) -> bool {
        assert!(self.error.is_none(), "guest failed: {:?}", self.error);
        self.child.is_some() && !self.loading && self.visible == visible
    }
    #[cfg(feature = "preview")]
    /// Focus a ready child during the preview smoke test.
    pub fn focus_page(&self) {
        assert!(
            self.child.as_ref().is_some_and(Child::focus_page),
            "preview smoke test could not focus the page"
        );
    }
    #[cfg(all(feature = "preview", target_os = "macos"))]
    /// Whether the panel says that its page did not load.
    pub fn load_failed(&self) -> bool {
        self.error.is_some() && !self.loading
    }
    #[cfg(all(feature = "preview", target_os = "macos"))]
    /// Check page focus during the macOS preview smoke test.
    pub fn page_holds_keyboard(&self) -> bool {
        use wry::WebViewExtMacOS;
        macos::holds_keyboard(&self.child.as_ref().unwrap().web.webview())
    }
    /// Whether a native panel control has focus.
    pub fn contains_focus(&self, w: &Window, cx: &App) -> bool {
        self.focus.contains_focused(w, cx)
    }
    /// The address of the page, empty before the first one.
    pub fn page(&self) -> &str {
        &self.url
    }
    /// Whether this panel displays a file.
    pub fn attachment(&self) -> bool {
        matches!(self.guest, Guest::Attachment(_))
    }
    /// Restore the saved width preference and expansion mode.
    pub fn restore_layout(&mut self, width: Option<f32>, full: bool) {
        self.width = width;
        self.full = full;
    }
    fn layout_changed(&self, cx: &mut Context<Self>) {
        cx.emit(BrowserChange::Layout(self.width, self.full));
    }
    /// Compute the width that fits beside the native content.
    pub fn layout_width(&self, room: f32) -> f32 {
        if self.full {
            room
        } else {
            policy::width(self.width, room)
        }
    }
    /// Update the available space and whether a native overlay covers the page.
    pub fn layout(&mut self, inset: f32, card: CardInsets, covered: bool, cx: &mut Context<Self>) {
        if self.inset != inset || self.card != card || self.covered != covered {
            self.card = card;
            self.inset = inset;
            self.covered = covered;
            cx.notify()
        }
    }
    /// Deny open prompts, release the engine and cancel any pending sign-in.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.dismiss();
        // Focus changes and removal from the view hierarchy can autorelease
        // references to the page. Drain them before announcing Closed.
        #[cfg(target_os = "macos")]
        objc2::rc::autoreleasepool(|_| drop(self.child.take()));
        #[cfg(not(target_os = "macos"))]
        drop(self.child.take());
        self.login.take();
        #[cfg(target_os = "linux")]
        if gtk::is_initialized_main_thread() {
            cx.spawn(async move |_, cx| {
                for _ in 0..40 {
                    linux::pump();
                    cx.background_executor()
                        .timer(Duration::from_millis(25))
                        .await;
                }
            })
            .detach();
        }
        self.closed = true;
        cx.emit(Closed);
        cx.notify();
    }
    /// Close the panel before it can be reused by another profile.
    pub fn session_changed(&mut self, profile: Option<&str>, cx: &mut Context<Self>) {
        if profile != Some(&self.profile) {
            self.close(cx)
        }
    }
    fn dismiss(&mut self) {
        if let Some(q) = self.prompt.take() {
            q.answer(false)
        }
        if let Some(c) = &self.child {
            c.dismiss()
        }
    }
    /// Clear what belongs to the page on show if `url` may take its place.
    fn leave_page(&mut self, url: String) -> Option<String> {
        if self.login.is_some() || !policy::web(&url) || !matches!(self.guest, Guest::SidePanel(_))
        {
            return None;
        }
        self.dismiss();
        self.permissions = false;
        self.error = None;
        self.invalid = false;
        Some(url)
    }
    /// Follow a workspace move without overwriting an address being typed.
    pub fn replace_page(&mut self, url: String, cx: &mut Context<Self>) {
        let typed = self.address.read(cx).text().to_owned();
        let editing = typed != self.url;
        self.navigate(url, cx);
        if editing {
            self.address
                .update(cx, |field, cx| field.set_text(typed, cx));
        }
    }
    fn navigate(&mut self, url: String, cx: &mut Context<Self>) {
        let Some(url) = self.leave_page(url) else {
            return;
        };
        self.set_url(url, cx);
        if let Some(c) = &self.child
            && let Err(e) = c.web.load_url(&self.url)
        {
            self.error = Some(e.to_string())
        }
        cx.notify()
    }
    fn set_url(&mut self, url: String, cx: &mut Context<Self>) {
        self.url = url;
        self.address
            .update(cx, |field, cx| field.set_text(self.url.clone(), cx));
    }
    fn open_find(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = &self.child {
            c.return_focus();
        }
        self.finding = true;
        self.query.update(cx, |q, cx| q.select_all(w, cx));
        cx.notify();
    }
    fn find(&mut self, forward: bool, fresh: bool, cx: &mut Context<Self>) {
        let Some(c) = &self.child else { return };
        let query = self.query.read(cx).text();
        if fresh {
            self.generation += 1;
            self.search.stop();
            self.found = Default::default()
        }
        // Selection scripts are best effort during navigation. The next load
        // resets the generation and the result count, even without a callback.
        if query.is_empty() || !self.finding {
            let _ = c.web.evaluate_script(find::CLEAR_SELECTION_SCRIPT);
        } else {
            let generation = self.generation;
            let tx = c.send.clone();
            let script = find::find_script(query, self.search.begin(query, forward, fresh));
            let _ = c.web.evaluate_script_with_callback(&script, move |s| {
                let _ = tx.send(Event::Count(generation, s.parse().unwrap_or_default()));
            });
        }
        cx.notify()
    }
    fn event(&mut self, e: Event, w: &mut Window, cx: &mut Context<Self>) {
        #[cfg(feature = "preview")]
        if std::env::var_os("AGENTRQ_PREVIEW_SMOKE_DIR").is_some() {
            match &e {
                Event::Loading(_) => eprintln!("Navigation started"),
                Event::Ready(_) => eprintln!("Navigation finished"),
                Event::Failed(reason) => eprintln!("Navigation failed: {reason}"),
                Event::Crashed => eprintln!("Navigation failed: web content process terminated"),
                _ => {}
            }
        }
        match e {
            Event::Download(Some(path)) => {
                let reply = w.prompt(
                    PromptLevel::Info,
                    "Download complete",
                    Some(&path.to_string_lossy()),
                    &["Show in folder", "Close"],
                    cx,
                );
                w.spawn(cx, async move |cx| {
                    if matches!(reply.await, Ok(0)) {
                        let _ = cx.update(|_, cx| system::open::reveal(cx, &path));
                    }
                })
                .detach();
            }
            Event::Download(None) => {
                // Informational prompt with just one button.
                drop(w.prompt(PromptLevel::Info, "Download failed", None, &["OK"], cx));
            }
            // A page asked for this, and stays until the new one arrives: the
            // address must name the page on show, so Loading sets it.
            Event::Open(url) => {
                if let Some(url) = self.leave_page(url)
                    && let Some(c) = &self.child
                    && let Err(e) = c.web.load_url(&url)
                {
                    self.error = Some(e.to_string())
                }
                cx.notify()
            }
            Event::Loading(url) => {
                self.loading = true;
                self.error = None;
                self.dismiss();
                self.search.stop();
                self.generation += 1;
                self.found = Default::default();
                if url != self.url && policy::web(&url) {
                    self.set_url(url, cx)
                }
            }
            Event::Ready(url) => {
                self.next_history = Instant::now();
                self.presented = true;
                self.loading = false;
                if let Some(page) = policy::web_url(&url) {
                    if self.login.is_none() && !self.attachment() && can_restore(&page) {
                        cx.emit(BrowserChange::Loaded(url.clone()));
                    }
                    if url != self.url {
                        self.set_url(url, cx)
                    }
                }
            }
            Event::Failed(e) => {
                self.loading = false;
                self.error = Some(e)
            }
            Event::Crashed => {
                self.dismiss();
                self.child = None;
                self.presented = false;
                self.loading = false;
                self.error = Some("The page stopped responding.".into())
            }
            Event::Toolbar => {
                if let Some(child) = &self.child {
                    child.return_focus();
                }
                w.focus(&self.close_focus, cx);
            }
            Event::Find if self.login.is_none() => self.open_find(w, cx),
            Event::Count(id, count) if id == self.generation => {
                self.found = self.search.counted(count)
            }
            _ => return,
        }
        cx.notify()
    }
    fn end_login(&mut self, result: Outcome, cx: &mut Context<Self>) {
        let login = self.login.take();
        self.close(cx);
        if let Some(login) = login {
            login.finish(result)
        }
    }
    fn poll_delay(&self) -> Option<Duration> {
        let active =
            self.loading || self.drag_origin.is_some() || self.login.is_some() || self.finding;
        (!self.closed).then_some(Duration::from_millis(if active { 16 } else { 80 }))
    }
    #[cfg(target_os = "linux")]
    fn frame(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.tick(w, cx);
        if !self.closed {
            let panel = cx.weak_entity();
            w.on_next_frame(move |w, cx| {
                // A frame already scheduled when the panel closes is the last.
                let _ = panel.update(cx, |panel, cx| panel.frame(w, cx));
            });
        }
    }
    fn tick(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        #[cfg(target_os = "linux")]
        if self.child.is_some() {
            linux::pump()
        }
        if let Some(login) = &self.login
            && let Err(reason) = login.check(Instant::now())
        {
            self.end_login(Err(reason), cx);
            return;
        }
        let Some(b) = self.bounds.get() else { return };
        if self.child.is_none() && !self.url.is_empty() && self.error.is_none() && !self.permissions
        {
            match Child::new(
                w,
                b,
                &self.guest,
                self.login.as_ref(),
                &self.dir,
                &self.profile,
                &self.url,
            ) {
                Ok(c) => {
                    self.child = Some(c);
                    self.last = Some(b);
                    self.visible = true;
                    self.loading = true;
                }
                Err(e) => {
                    #[cfg(feature = "preview")]
                    if std::env::var_os("AGENTRQ_PREVIEW_SMOKE_DIR").is_some() {
                        eprintln!("Navigation failed: {e}");
                    }
                    self.error = Some(e)
                }
            }
            cx.notify()
        }
        while let Some(e) = self.child.as_ref().and_then(|c| c.events.try_recv().ok()) {
            self.event(e, w, cx)
        }
        if self.login.is_some() && self.error.is_some() {
            self.end_login(Err("Cannot load the sign-in page"), cx);
            return;
        }
        let Some(c) = &self.child else { return };
        #[cfg(target_os = "macos")]
        c.check_focus();
        if let Some(login) = self.login.as_mut() {
            if let Ok(address) = c.web.url()
                && policy::web(&address)
                && self.url != address
            {
                self.url = address;
                cx.notify();
            }
            if let Some(outcome) = login.poll(c, Instant::now()) {
                self.end_login(outcome, cx);
                return;
            }
        }
        let visible = (self.presented || !self.loading)
            && !self.covered
            && !self.permissions
            && self.error.is_none()
            && self.drag_origin.is_none();
        let resize = needs_resize(self.visible, visible, self.last, b);
        if self.visible != visible {
            if !visible {
                c.return_focus()
            }
            // Visibility requests can race a terminating engine. Record the
            // requested state once instead of retrying on every frame.
            let _ = c.web.set_visible(visible);
            self.visible = visible;
        }
        if resize && c.web.set_bounds(b).is_ok() {
            self.last = Some(b);
        }
        self.poll_history(cx);
        self.poll_permissions(cx);
    }

    fn poll_history(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.child else { return };
        // Same-document history changes can arrive without a page load.
        let now = Instant::now();
        if now >= self.next_history {
            self.next_history = now + Duration::from_millis(250);
            let nav = (
                c.web.can_go_back().unwrap_or(false),
                c.web.can_go_forward().unwrap_or(false),
            );
            if nav != (self.back, self.forward) {
                (self.back, self.forward) = nav;
                cx.notify()
            }
        }
    }

    fn poll_permissions(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.child else { return };
        if let Some(q) = self.prompt.take_if(|q| q.expires <= Instant::now()) {
            q.answer(false);
            cx.notify()
        }
        if self.prompt.is_none() {
            let next = c.pending.borrow_mut().pop_front();
            if let Some(q) = next {
                if q.origin != origin_of(&self.url) || q.expires <= Instant::now() {
                    q.answer(false)
                } else if let Some(allow) = decision(&self.store, &q.origin, &q.keys) {
                    q.answer(allow)
                } else {
                    self.prompt = Some(q);
                    cx.notify()
                }
            }
        }
    }
}

// Showing the Linux child can restore its original allocation after a load error.
// Reapply the current panel bounds even if the parent did not move while hidden.
fn needs_resize(was_visible: bool, visible: bool, last: Option<Rect>, bounds: Rect) -> bool {
    visible && (!was_visible || last != Some(bounds))
}

fn decision(store: &PermissionStore, origin: &str, keys: &[String]) -> Option<bool> {
    if keys.is_empty()
        || keys
            .iter()
            .any(|k| store.get(origin, k) == Some(PermissionDecision::Block))
    {
        Some(false)
    } else if keys
        .iter()
        .all(|k| store.get(origin, k) == Some(PermissionDecision::Allow))
    {
        Some(true)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{PermissionStore, Rect, decision, needs_resize};
    #[test]
    fn reapply_expanded_bounds_on_recovery() {
        let bounds = Rect::default();
        let mut smaller = bounds;
        smaller.size = wry::dpi::PhysicalSize::new(300u32, 500u32).into();
        assert!(needs_resize(false, true, Some(bounds), bounds));
        assert!(!needs_resize(true, true, Some(bounds), bounds));
        assert!(!needs_resize(true, false, Some(smaller), bounds));
        assert!(needs_resize(true, true, Some(smaller), bounds));
    }

    #[test]
    fn permissions_are_scoped_and_revocable() {
        let root = std::env::temp_dir().join(format!("panel-test-{}", std::process::id()));
        let store = PermissionStore::new(&root, "a");
        let url = "https://site.test";
        let keys = ["camera".into(), "microphone".into()];
        assert_eq!(decision(&store, url, &[]), Some(false));
        store.set(url, "camera", "allow");
        assert_eq!(decision(&store, url, &keys), None);
        store.set(url, "microphone", "allow");
        assert_eq!(decision(&store, url, &keys), Some(true));
        assert_eq!(decision(&store, "https://other.test", &keys), None);
        let other = PermissionStore::new(&root, "b");
        other.load();
        assert_eq!(decision(&other, url, &keys), None);
        store.set(url, "camera", "block");
        assert_eq!(decision(&store, url, &keys), Some(false));
        store.remove(url, None);
        assert!(store.list().is_empty());
        store.forget();
    }
}

#[cfg(test)]
mod state_tests {
    use super::{Event, Guest, Panel};
    #[gpui::test]
    fn private_panel_disables_browser_actions_and_closes_once(cx: &mut gpui::TestAppContext) {
        for timeout in [false, true] {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut request = client::sign_in::start("https://server.test").unwrap();
            if timeout {
                request.deadline = std::time::Instant::now();
            }
            let login = super::SignIn::new(request, move |outcome| tx.send(outcome).unwrap());
            let (panel, cx) = cx.add_window_view(move |w, cx| Panel::sign_in(login, false, w, cx));
            cx.update(|w, app| {
                panel.update(app, |panel, cx| {
                    panel.event(Event::Open("https://elsewhere.test/".into()), w, cx);
                    panel.event(Event::Find, w, cx);
                    assert!(!panel.finding);
                    assert_eq!(panel.url, "https://server.test/login");
                    if timeout {
                        panel.tick(w, cx);
                    } else {
                        panel.session_changed(None, cx);
                    }
                    assert!(panel.closed && panel.login.is_none() && panel.child.is_none());
                    panel.close(cx);
                })
            });
            assert_eq!(
                rx.try_recv().unwrap().unwrap_err(),
                if timeout {
                    "Sign-in timed out"
                } else {
                    super::CANCELLED
                }
            );
            assert!(rx.try_recv().is_err());
        }
    }
    #[gpui::test]
    fn merged_workspace_keeps_the_unsubmitted_address_through_load(cx: &mut gpui::TestAppContext) {
        let (panel, win) = cx.add_window_view(|w, cx| {
            Panel::new(
                Guest::SidePanel("https://site.test/workspaces/old".into()),
                std::env::temp_dir().join("guest-merge-test"),
                "example".into(),
                false,
                w,
                cx,
            )
        });
        win.update(|w, cx| {
            panel.update(cx, |p, cx| {
                let url = "https://site.test/workspaces/new";
                p.address
                    .update(cx, |field, cx| field.set_text("draft".to_owned(), cx));
                p.replace_page(url.into(), cx);
                p.event(Event::Loading(url.into()), w, cx);
                p.event(Event::Ready(url.into()), w, cx);
                assert_eq!(p.page(), url);
                assert_eq!(p.address.read(cx).text(), "draft");
            })
        });
    }

    #[gpui::test]
    fn return_opens_the_typed_address(cx: &mut gpui::TestAppContext) {
        let (panel, cx) = cx.add_window_view(|w, cx| {
            Panel::new(
                Guest::SidePanel(String::new()),
                std::env::temp_dir().join("guest-address-test"),
                "alice".into(),
                false,
                w,
                cx,
            )
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_input("localhost:3922/a");
        cx.simulate_keystrokes("enter");
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.url, "http://localhost:3922/a");
            assert_eq!(panel.address.read(cx).text(), panel.url);
        });
    }
    #[gpui::test]
    fn loading_centers_below_the_panel_toolbar(cx: &mut gpui::TestAppContext) {
        let (panel, win) = cx.add_window_view(|w, cx| {
            Panel::new(
                Guest::SidePanel(String::new()),
                std::env::temp_dir().join("guest-loading-test"),
                "example".into(),
                false,
                w,
                cx,
            )
        });
        win.update(|w, cx| {
            panel.update(cx, |p, cx| {
                p.event(Event::Loading("https://site.test/".into()), w, cx)
            });
            w.draw(cx).clear(cx);
        });
        let card = win.debug_bounds("guest-card").unwrap();
        let mark = win.debug_bounds("loading-sign").unwrap();
        let delta = mark.center() - card.center();
        assert!(
            delta.x.abs() <= gpui::px(1.) && (delta.y - gpui::px(20.5)).abs() <= gpui::px(1.),
            "{card:?} {mark:?}"
        );
    }

    #[gpui::test]
    fn session_and_navigation_events(cx: &mut gpui::TestAppContext) {
        for next in [None, Some("bob")] {
            let (panel, cx) = cx.add_window_view(|w, cx| {
                Panel::new(
                    Guest::SidePanel(String::new()),
                    std::env::temp_dir().join("guest-state-test"),
                    "alice".into(),
                    false,
                    w,
                    cx,
                )
            });
            cx.update(|w, app| {
                panel.update(app, |panel, cx| {
                    assert!(panel.child.is_none());
                    panel.session_changed(Some("alice"), cx);
                    assert!(!panel.closed);
                    panel.event(Event::Open("file:///token".into()), w, cx);
                    assert!(panel.url.is_empty());
                    let url = "https://site.test/";
                    panel.event(Event::Open(url.into()), w, cx);
                    // One that never answers must not lend the page its name.
                    assert!(panel.url.is_empty());
                    assert!(panel.address.read(cx).text().is_empty());
                    panel.event(Event::Loading(url.into()), w, cx);
                    assert!(panel.loading);
                    assert_eq!(
                        panel.poll_delay(),
                        Some(std::time::Duration::from_millis(16))
                    );
                    panel.event(Event::Ready(url.into()), w, cx);
                    assert!(!panel.loading);
                    assert_eq!(
                        panel.poll_delay(),
                        Some(std::time::Duration::from_millis(80))
                    );
                    assert!(panel.next_history <= std::time::Instant::now());
                    assert_eq!(panel.address.read(cx).text(), url);
                    panel.event(Event::Count(panel.generation - 1, 42), w, cx);
                    assert_eq!(panel.found.total, 0);
                    panel.event(Event::Failed("offline".into()), w, cx);
                    assert_eq!(panel.error.as_deref(), Some("offline"));
                    panel.event(Event::Crashed, w, cx);
                    assert!(panel.child.is_none());
                    assert_eq!(panel.url, url);
                    panel.session_changed(next, cx);
                    assert!(panel.closed);
                    assert_eq!(panel.poll_delay(), None);
                    #[cfg(target_os = "linux")]
                    panel.frame(w, cx);
                })
            });
        }
    }
}
