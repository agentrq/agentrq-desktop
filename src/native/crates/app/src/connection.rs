// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Sign-in and the delivery boundary for the background worker.
use super::*;
use crate::worker::{self, Command, Update};
use ui::editor::{Editor, Mode};

#[path = "screens/login.rs"]
mod login;
#[path = "pictures.rs"]
mod pictures;
#[path = "profiles.rs"]
mod profiles;
#[path = "screens/connection.rs"]
mod server;

/// The server did not confirm a sign-out.
const STILL_SIGNED: &str =
    "The server could not be reached, so you are still signed in. Try logging out again.";

#[derive(Default)]
pub(super) struct Connection {
    pictures: pictures::Pictures,
    pub(super) titles: Option<worker::titles::Inbox>,
    pub(super) user: String,
    pub(super) people: HashMap<String, (String, String)>,
    requested: HashSet<String>,
    tx: Option<async_channel::Sender<Command>>,
    pump: Option<gpui::Task<()>>,
    address: Option<Entity<Editor>>,
    address_generation: usize,
    /// A mismatched invitation may survive logout only on the originating server.
    invitation_origin: Option<String>,
    locked: bool,
    pub(super) signup: bool,
    invited: bool,
    region_step: login::RegionStep,
    pub(super) config: Option<client::routes::GetAuthConfigReply>,
    secret: Option<Entity<Editor>>,
    busy: bool,
    pub(super) login: Option<guest::SignIn>,
    profiles: Vec<client::profiles::Profile>,
    live: HashSet<String>,
    can_cancel: bool,
    cancelling: bool,
    removing: Option<String>,
    pub signed: bool,
    /// The worker was asked to leave this account and has yet to do so.
    pub(super) leaving: bool,
    pub(super) offline: bool,
    pub(super) resuming: HashSet<String>,
    pub(super) addons: Vec<String>,
    pub(super) linked_addons: Option<Vec<String>>,
    resume: Option<(String, String)>,
    /// Profile, destination account and workspace for the next sign-in only.
    pub(super) moved_workspace: Option<(String, String, String)>,
    moved_account: Option<(String, String, Vec<String>)>,
    arrived: Option<Vec<String>>,
    pub drafts: crate::drafts::Drafts,
    pub teams: Vec<(String, String)>,
    pub team_sizes: HashMap<String, i64>,
    pub team_versions: HashMap<String, i64>,
    pub team_name_field: Option<(String, bool, Entity<Editor>)>,
    pub pending_invitations: Option<usize>,
    pub team_tasks: Vec<Task>,
    pub answering: HashMap<Key, (String, String)>,
    pub team_error: String,
    pub team_loaded: bool,
    pub team_spaces: Vec<Space>,
    pub team_id: String,
    previous_teams: HashMap<String, (Vec<Task>, Vec<Space>)>,
    pub last_team: String,
    pub(super) merged: HashMap<String, String>,
    pub(super) moved: HashMap<Key, String>,
    pub(super) by_hand: HashSet<Key>,
    watching: HashSet<Key>,
    pub(super) resolving: Option<String>,
    pub last_pages: HashMap<String, String>,
    pub shares: HashMap<String, Vec<client::routes::TeamWorkspace>>,
}
impl Connection {
    pub(super) fn resolve_key(&self, key: &mut Key) {
        if let Some(into) = self.merged.get(&key.space) {
            key.space.clone_from(into);
        }
        if let Some(into) = self.moved.get(key) {
            key.space.clone_from(into);
        }
    }
}
#[cfg(test)]
impl Connection {
    pub(super) fn record_commands(&mut self) -> async_channel::Receiver<Command> {
        let (tx, rx) = async_channel::unbounded();
        self.tx = Some(tx);
        rx
    }
}

impl Desktop {
    pub(crate) fn moved_account(&mut self, account: String, names: Vec<String>) {
        self.connection.moved_account = Some((self.profile.clone(), account, names));
        self.reload_account();
    }
    pub(crate) fn take_arrival(&mut self) -> Option<Vec<String>> {
        self.connection.arrived.take()
    }
    pub(crate) fn dispatch(&self, cmd: Command) {
        // The worker reads what follows a switch as the next account's.
        if self.connection.leaving && !cmd.names_no_account() {
            return;
        }
        if let Some(tx) = &self.connection.tx {
            let _ = tx.try_send(cmd);
        }
    }
    // Start once when the interactive window opens. Rendering must never start
    // an OS thread or bind its updates to a transient view scheduler.
    pub(crate) fn connect(&mut self, cx: &mut Context<Self>) {
        let p = if self.dark { theme::DARK } else { theme::LIGHT };
        if self.demo || self.connection.tx.is_some() {
            return;
        }
        let address = cx.new(|cx| server::address_field(p, cx));
        cx.subscribe(&address, |desktop, _, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Submit(_)) {
                desktop.probe_server(cx);
            }
            cx.notify();
        })
        .detach();
        self.connection.address = Some(address);
        let (tx, updates) = worker::start(cx.try_global::<system::Events>().cloned());
        self.connection.tx = Some(tx);
        self.connection.pump = Some(cx.spawn(async move |view, cx| {
            while let Ok(event) = updates.recv().await {
                if view
                    .update(cx, |this, cx| {
                        this.stream_update(event, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
    pub(super) fn route_changed(&mut self) {
        if let Some(old) = router::resolve(&self.path).workspace
            && let Some(into) = self.connection.merged.get(&old)
        {
            router::replace_workspace(&mut self.path, &old, into);
        }
        if let Some(key) = self.task_shown()
            && let Some(into) = self.connection.moved.get(&key)
        {
            router::replace_workspace(&mut self.path, &key.space, into);
        }
        if router::resolve(&self.path).main == "V016" {
            if self.connection.signed {
                self.path = "/tasks/active".into();
            } else {
                self.connection.signup = self.path == "/signup";
            }
        }
        if self.banners.show_closed(&self.path)
            && self.path.split(['?', '#']).next() != Some("/settings")
        {
            self.path = self.banners.pages[0].clone();
        }
        // A link can arrive while a confirmation for another page has focus.
        self.find = None;
        self.commands = None;
        self.announcements.clear();
        self.navigation = Default::default();
        self.team_extra = 0;
        self.cancel_voice();
        self.request += 1;
        self.work.leave();
        if matches!(
            router::resolve(&self.path).main,
            "V020" | "V021" | "AV014" | "AV015"
        ) {
            self.pages.refresh();
        }
        self.blockers = None;
        self.preview = None;
        self.trajectory = false;
        let team = self.team().trim_start_matches("/teams/").to_string();
        if !team.is_empty() {
            self.connection.last_team.clone_from(&team);
        }
        if team != self.connection.team_id {
            let c = &mut self.connection;
            if c.team_loaded
                && c.team_error.is_empty()
                && c.teams.iter().any(|(id, _)| id == &c.team_id)
            {
                c.previous_teams.insert(
                    c.team_id.clone(),
                    (
                        std::mem::take(&mut c.team_tasks),
                        std::mem::take(&mut c.team_spaces),
                    ),
                );
            }
            c.team_id = team.clone();
            let previous = c.previous_teams.remove(&team);
            c.team_loaded = previous.is_some();
            (c.team_tasks, c.team_spaces) = previous.unwrap_or_default();
            c.team_error.clear();
            self.dispatch(Command::Team(team));
        }
        let r = router::resolve(&self.path);
        if self.team().is_empty() && r.main == "V028" {
            let name = filter(&self.path);
            if name != "active" && !self.board.pages.contains_key(name) {
                self.dispatch(Command::Page(name.to_owned(), 0));
            }
        }
        let key = self.task_shown();
        for (k, t) in &mut self.threads {
            if Some(k) != key.as_ref() {
                t.trace.live.clear();
                t.trace.working = Default::default();
                t.trace.timer = None;
                if t.trace.tab == "Diff" {
                    t.trace.tab = "Summary";
                }
            }
        }
        let leaving = self.threads.iter().find_map(|(k, t)| {
            (Some(k) != key.as_ref() && t.chat.delayed.is_some()).then(|| k.clone())
        });
        if let Some(old) = leaving {
            self.flush_delayed(&old);
        }
        self.watch_queues();
        self.connection.resolving = None;
        // Tasks, boards and reports can be opened without ever reading the
        // workspace. Resolve an ID missing from the sidebar before subscribing.
        if let Some(id) = r.workspace
            && self.connection.signed
            && !self.demo
            && self.connection.tx.is_some()
            && self.board.space(&id).is_none()
            && !(r.main == "V032" && self.team().is_empty())
            && !self.connection.merged.values().any(|v| v == &id)
        {
            self.resolve_workspace(id);
        } else {
            self.dispatch(Command::Open(key))
        }
    }
    /// The task on the page, by itself or beside a board.
    pub(super) fn task_shown(&self) -> Option<Key> {
        let r = router::resolve(&self.path);
        (r.main == "V026" || r.chat == Some("V026"))
            .then(|| Key::from_path(&self.path))
            .flatten()
    }
    /// Messages a sign-out deletes: what is queued, on screen or not.
    fn unsent(&self) -> usize {
        let queued = self.threads.values().map(|t| t.chat.queue.items.len());
        queued.sum::<usize>() + self.connection.drafts.waiting()
    }
    /// Sign out, asking first where that deletes messages. `page` is one that
    /// has no app around it, which words the question its own way.
    pub(crate) fn ask_logout(&mut self, page: bool) {
        self.flush_all();
        self.popup = match self.unsent() {
            0 => None,
            n => Some(Popup::Logout(n, page)),
        };
        if self.popup.is_none() {
            self.leave(Command::Logout);
        }
    }
    /// Let go what is still counting down.
    fn flush_all(&mut self) {
        let held: Vec<_> = self
            .threads
            .iter()
            .filter(|(_, t)| t.chat.delayed.is_some())
            .map(|(k, _)| k.clone())
            .collect();
        held.iter().for_each(|k| self.flush_delayed(k));
    }
    /// Send `cmd`, which leaves this account. A comment still counting down
    /// goes first, as it does when its task is left.
    pub(crate) fn leave(&mut self, cmd: Command) {
        self.connection.invitation_origin = (matches!(&cmd, Command::Logout)
            && router::resolve(&self.path).main == "AV001"
            && self.path.contains('#')
            && !self.profile_server().is_empty())
        .then(|| self.profile_server().to_owned());
        if let Some(titles) = self.connection.titles.take() {
            titles.close();
        }
        self.flush_all();
        self.dispatch(cmd);
        self.connection.leaving = true;
    }
    fn restore_queues(&mut self) {
        for key in self.connection.drafts.pending() {
            let saved = self.connection.drafts.take_queue(&key);
            let needs_key = saved.iter().any(|p| p.key.is_empty());
            let queue = &mut self.threads.entry(key.clone()).or_default().chat.queue;
            queue.restore(saved);
            // Reconcile client keys with history before retrying a lost POST.
            queue.relocating = true;
            if needs_key {
                self.keep_queue(&key);
            }
        }
    }

    pub(crate) fn watch_queues(&mut self) {
        if !self.connection.signed || self.connection.leaving {
            return;
        }
        let shown = self.task_shown();
        let keys = self
            .threads
            .iter()
            .filter(|(key, thread)| {
                !shown.as_ref().is_some_and(|k| k.id == key.id)
                    && thread.chat.queue.items.iter().any(|p| !p.held)
            })
            .map(|(k, _)| k.clone())
            .collect::<HashSet<_>>();
        if self.connection.watching != keys {
            self.connection.watching.clone_from(&keys);
            self.dispatch(Command::WatchQueues(keys));
        }
    }

    /// Tasks with messages queued for an agent that cannot take one.
    fn waiting_replies(&self) -> Vec<Key> {
        self.threads
            .iter()
            .filter(|(k, t)| {
                !t.chat.queue.items.is_empty() && !self.board.replies(k, false).can_send
            })
            .map(|(k, _)| k.clone())
            .collect()
    }

    fn resume_replies(&mut self, waiting: Vec<Key>) {
        for key in waiting {
            // History can precede the fork's workspace and its turn capabilities.
            if let Some(t) = self.threads.get_mut(&key) {
                t.update_working(&self.board, &key);
            }
            self.drain_reply(&key);
        }
    }

    pub(super) fn stream_update(&mut self, mut event: Update, cx: &mut Context<Self>) {
        match &mut event {
            Update::RecoverDrafts(key)
            | Update::TaskRead(key, _)
            | Update::Feed(key, ..)
            | Update::Plan(key, _)
            | Update::Links(key, _)
                if self.connection.merged.contains_key(&key.space)
                    || self.connection.moved.contains_key(key) =>
            {
                return;
            }
            Update::TaskRead(key, result)
                if self
                    .threads
                    .get(key)
                    .is_some_and(|t| t.load == *result && !t.chat.queue.relocating) =>
            {
                return;
            }
            Update::ToolActivity(key, activity)
                if !self.trajectory && Key::from_path(&self.path).as_ref() == Some(key) =>
            {
                if let Some(t) = self.threads.get_mut(key)
                    && t.trace.update_live(activity, cx)
                {
                    let end = t.list.item_count() - 1;
                    t.list.remeasure_items(end..end + 1);
                    return;
                }
            }
            Update::Feed(key, start, changes, calls) if !self.trajectory && changes.is_empty() => {
                if let Some(t) = self.threads.get_mut(key)
                    && t.messages.len() == *start
                    && t.trace.append_live(calls, cx)
                {
                    let end = t.list.item_count() - 1;
                    t.list.remeasure_items(end..end + 1);
                    return;
                }
            }
            _ => {}
        }
        self.receive(event, cx);
        cx.notify();
    }

    fn receive(&mut self, event: Update, cx: &mut Context<Self>) {
        match event {
            Update::TaskMoved(key, into, sent) => self.move_task(key, into, sent, cx),
            Update::ResolvedWorkspace(id, into) => {
                if self.connection.resolving.as_ref() == Some(&id) {
                    self.connection.resolving = None;
                    if !into.is_some_and(|into| self.merge_workspace(&id, &into, cx)) {
                        self.dispatch(Command::Open(self.task_shown()));
                    }
                }
            }
            Update::RetryProbe => {
                self.connection.busy = false;
                self.probe_server(cx);
            }
            Update::Maintenance(notice) => {
                self.maintenance = notice;
                if self.maintenance.is_none() && self.connection.signed {
                    self.pages.refresh();
                    self.dispatch(Command::Open(self.task_shown()));
                }
            }
            Update::TitleInbox(inbox) => {
                if self.connection.leaving {
                    inbox.close();
                } else {
                    self.connection.titles = Some(inbox);
                }
            }
            Update::Banners(banners) => self.banners = banners,
            Update::Workspace(serial, reply) => self.receive_workspace(serial, reply, cx),
            Update::Profiles(url, profiles, locked) => {
                self.connection.leaving = false;
                if self
                    .connection
                    .invitation_origin
                    .as_ref()
                    .is_some_and(|origin| origin.trim_end_matches('/') != url.trim_end_matches('/'))
                {
                    self.connection.invitation_origin = None;
                    if router::resolve(&self.path).main == "AV001" {
                        self.path = "/tasks/active".into();
                    }
                }
                if self
                    .connection
                    .address
                    .as_ref()
                    .is_none_or(|a| a.read(cx).value() != url)
                {
                    self.connection.config = None;
                    self.connection.secret = None;
                    self.connection.signup = self.path == "/signup";
                    self.connection.invited = false;
                    self.connection.region_step = Default::default();
                }
                self.connection.profiles = profiles;
                self.connection.locked = locked;
                // Profiles can arrive after the first frame has already mounted the form.
                self.connection.address_generation =
                    self.connection.address_generation.wrapping_add(1);
                if let Some(addr) = &self.connection.address {
                    addr.update(cx, |e, cx| {
                        e.disabled = locked;
                        e.set_value(&url, cx)
                    });
                }
            }
            Update::CanCancel(enabled) => {
                self.connection.can_cancel = enabled;
                if self.connection.cancelling || enabled {
                    self.connection.busy = false;
                    self.connection.cancelling = false;
                }
            }
            Update::Picture(key, image) => self.connection.pictures.ready(key, image, cx),
            Update::Identity(..) | Update::ProfileExpired(_) if self.connection.leaving => {}
            Update::ProfileExpired(id) => {
                self.connection.live.remove(&id);
            }
            Update::Identity(id, account) => {
                if let Some(row) = self.connection.profiles.iter_mut().find(|p| p.id == id) {
                    row.account = Some(account);
                    if id == self.profile && self.connection.signed {
                        self.account = profiles::title(row).to_owned();
                    }
                    self.connection.live.insert(id);
                }
            }
            Update::Removed(id) => {
                self.connection.profiles.retain(|p| p.id != id);
                self.connection.live.remove(&id);
                #[cfg(target_os = "macos")]
                guest::forget_profile(&id);
            }
            Update::Browser(login) => {
                self.close_guest(cx);
                self.connection.login = Some(login);
            }
            Update::LoginEnded(message) => {
                self.close_guest(cx);
                self.connection.busy = false;
                self.toast = message;
            }
            Update::Signed(user, name, api, id, drafts, landing, addons, linked) => {
                self.connection.invitation_origin = None;
                self.reads = Default::default();
                self.connection.previous_teams.clear();
                self.connection.merged.clear();
                self.connection.moved.clear();
                self.connection.by_hand.clear();
                self.connection.watching.clear();
                self.connection.resolving = None;
                self.connection.team_loaded = false;
                self.page_generation += 1;
                self.connection.user = user;
                self.connection.offline = false;
                self.connection.secret = None;
                self.connection.signup = false;
                self.connection.invited = false;
                self.connection.region_step = Default::default();
                self.connection.addons = addons;
                if landing.is_some() {
                    self.connection
                        .addons
                        .retain(|a| a != "teams" && a != "projects");
                }
                self.connection.linked_addons = linked;
                cx.set_global(drafts.launches());
                self.panel = drafts.browser.open;
                self.connection.drafts = drafts;
                self.restore_queues();
                if let Some((profile, account, workspace)) = self.connection.moved_workspace.take()
                    && profile == id
                    && api.page_account().unwrap_or(&self.connection.user) == account
                {
                    self.path = format!("/workspaces/{workspace}?moved={workspace}");
                }
                self.connection.arrived = None;
                if let Some((profile, account, names)) = self.connection.moved_account.take()
                    && profile == id
                    && api.page_account().unwrap_or(&self.connection.user) == account
                {
                    self.path = "/settings?tab=addon-authn-organization&moved=all".into();
                    self.connection.arrived = Some(names);
                }
                cx.set_global(terminal::SessionClient(api));
                if let Some((profile, path)) = self.connection.resume.take()
                    && profile == id
                {
                    self.path = path;
                }
                if let Some(path) = landing {
                    self.path = path.into();
                }
                self.connection.live.insert(id.clone());
                self.profile = id;
                self.account = name;
                self.connection.signed = true;
                if self.toast.as_deref() == Some(worker::UNREACHABLE) {
                    self.toast = None;
                }
                system::set_menus(cx, true);
                self.connection.busy = false;
                self.dismiss();
                self.route_changed()
            }
            Update::TeamChanged(id) => {
                if self.connection.team_id == id {
                    self.pages.refresh();
                    if matches!(router::resolve(&self.path).main, "AV011" | "AV012") {
                        self.work.refresh_team();
                    }
                    cx.emit(crate::screens::account::TeamChanged(id.clone()));
                    self.dispatch(Command::Team(id));
                    if let Some(key) = self.task_shown() {
                        self.dispatch(Command::Open(Some(key)));
                    }
                }
            }
            Update::RecoverDrafts(key) => {
                if self.connection.leaving
                    || !self.connection.team_id.is_empty()
                    || self.task_shown().as_ref() != Some(&key)
                {
                    return;
                }
                // A move while the app was closed can leave several old addresses.
                for space in self.connection.drafts.take_addresses(&key.id) {
                    if space != key.space {
                        self.move_task(
                            Key {
                                space,
                                id: key.id.clone(),
                            },
                            key.space.clone(),
                            false,
                            cx,
                        );
                    }
                }
                // The feed preceded the move. Check its entire history before
                // TaskRead unlocks any replies restored under an old address.
                if let Some(t) = self.threads.get_mut(&key)
                    && t.chat.queue.relocating
                {
                    t.update_working(&self.board, &key);
                    if t.chat.queue.receive(&t.messages) {
                        self.keep_queue(&key);
                    }
                }
            }
            Update::TaskRead(key, result) => {
                let thread = self.threads.entry(key.clone()).or_default();
                let arrived = result == Some(client::live::DetailRead::Loaded)
                    // Only the personal history can reconcile a saved outgoing reply.
                    && (self.connection.team_id.is_empty() || self.connection.watching.contains(&key))
                    && std::mem::take(&mut thread.chat.queue.relocating);
                if let Some(read) = &result {
                    thread.database_away = *read == client::live::DetailRead::DatabaseAway;
                }
                // A refresh failure must leave the live editor and its draft in place.
                if thread.load != Some(client::live::DetailRead::Loaded)
                    || (!self.connection.team_id.is_empty()
                        && result == Some(client::live::DetailRead::Gone))
                {
                    thread.load = result;
                }
                if arrived {
                    self.drain_reply(&key);
                }
            }
            Update::AgentSession(id, resuming) => {
                if resuming {
                    self.connection.resuming.insert(id);
                } else {
                    self.connection.resuming.remove(&id);
                }
            }
            Update::Disconnected => {
                self.connection.resuming.clear();
                self.connection.offline = true;
                self.toast = Some("Disconnected. Reconnecting…".into());
            }
            Update::CheckMachine => {
                for t in self.threads.values_mut() {
                    t.chat.machine_read = None;
                }
            }
            Update::Reconnected => {
                for t in self.threads.values_mut() {
                    t.chat.machine_read = None;
                }
                self.connection.offline = false;
                if self.toast.as_deref() == Some("Disconnected. Reconnecting…") {
                    self.toast = None;
                }
                // Events missed while away are not sent again.
                self.pages.refresh();
                if !self.connection.team_id.is_empty() {
                    cx.emit(crate::screens::account::TeamChanged(
                        self.connection.team_id.clone(),
                    ));
                    self.dispatch(Command::Team(self.connection.team_id.clone()));
                    if let Some(key) = self.task_shown() {
                        self.dispatch(Command::Open(Some(key)));
                    }
                }
                // What could not be delivered meanwhile.
                for key in self.threads.keys().cloned().collect::<Vec<_>>() {
                    self.drain_reply(&key);
                }
            }
            #[cfg(feature = "voice")]
            Update::VoiceLanguages(languages) => self.voice_languages = languages,
            Update::ShowTools(shown) => self.hide_tools = !shown,
            Update::Clock(format) => {
                // A save made while the initial read was pending wins.
                if !cx.has_global::<AccountClock>() {
                    cx.set_global(AccountClock::new(&format));
                }
            }
            Update::StreamToast(toast) => self.add_toast(toast, cx),
            Update::Presence(id, old, new, muted) => self.presence(id, old, new, muted, cx),
            Update::Released(held) => drop(held),
            Update::StillSigned => {
                self.connection.leaving = false;
                // What was asked for meanwhile went nowhere.
                let keys: Vec<_> = self.threads.keys().cloned().collect();
                for key in keys {
                    if let Some(t) = self.threads.get_mut(&key) {
                        t.chat.queue.finish(false);
                        t.chat.queue.stopped(true);
                        (t.chat.stopping, t.chat.forking) = (false, false);
                    }
                    self.drain_reply(&key);
                }
                self.dispatch(Command::Team(self.connection.team_id.clone()));
                self.route_changed();
                self.toast = Some(STILL_SIGNED.into());
                self.resume_workspace_changes(cx);
            }
            Update::SignedOut(expired) => {
                if let Some(titles) = self.connection.titles.take() {
                    titles.close();
                }
                self.reads = Default::default();
                self.connection.previous_teams.clear();
                self.connection.leaving = false;
                self.banners = Default::default();
                self.maintenance = None;
                self.toasts.clear();
                self.disconnects.clear();
                self.toast = None;
                self.connection.live.clear();
                self.connection.pictures.clear(cx);
                self.connection.user.clear();
                self.connection.people.clear();
                self.connection.requested.clear();
                self.connection.resuming.clear();
                if cx.has_global::<AccountClock>() {
                    cx.remove_global::<AccountClock>();
                }
                self.announcements.clear();
                self.cancel_voice();
                #[cfg(feature = "voice")]
                self.voice_languages.clear();
                self.connection.resume = expired.then(|| (self.profile.clone(), self.path.clone()));
                self.work = Default::default();
                self.close_guest(cx);
                if cx.has_global::<terminal::SessionClient>() {
                    cx.remove_global::<terminal::SessionClient>();
                    if cx.has_global::<crate::agent_picker::Launches>() {
                        cx.remove_global::<crate::agent_picker::Launches>();
                    }
                }
                self.dismiss();
                if expired {
                    self.toast = Some("Session expired. Sign in again to continue.".into())
                }
                self.connection.signed = false;
                system::set_menus(cx, false);
                self.set_workspaces(vec![], cx);
                self.connection.drafts = Default::default();
                self.connection.busy = false;
                self.commands = None;
                self.threads.clear();
                self.registry.clear();
                self.pages = Default::default();
                self.connection.answering.clear();
                self.task_layout = None;
                self.board = Board::default();
                self.families = Default::default();
                self.picked = None;
                self.scrolls.clear();
                self.lists.clear();
                self.list_rows.clear();
                self.archive = Default::default();
                self.workspace_writes.clear();
                self.merge_batch = None;
                self.history = History::default();
                if self.connection.invitation_origin.is_none()
                    || router::resolve(&self.path).main != "AV001"
                    || !self.path.contains('#')
                {
                    self.path = "/tasks/active".into();
                }
                self.client = client::Client::default();
                self.connection.addons.clear();
                self.connection.linked_addons = None;
                self.connection.last_team.clear();
                self.connection.last_pages.clear();
                self.connection.merged.clear();
                self.connection.moved.clear();
                self.connection.by_hand.clear();
                self.connection.watching.clear();
                self.connection.resolving = None;
                self.connection.shares.clear();
                self.cloning = Default::default();
                self.connection.teams.clear();
                self.connection.team_sizes.clear();
                self.connection.team_versions.clear();
                self.connection.team_name_field = None;
                self.connection.pending_invitations = None;
                self.connection.team_tasks.clear();
                self.connection.team_loaded = false;
                self.connection.team_error.clear();
                self.connection.team_spaces.clear();
                self.connection.team_id.clear();
                self.preview = None;
                self.panel = false;
                // A new profile's empty URL matches the cleared address below.
                // Drop the old server's providers before Profiles arrives.
                self.connection.config = None;
                self.connection.signup = false;
                self.connection.invited = false;
                self.connection.region_step = Default::default();
                self.connection.secret = None;
                if let Some(addr) = &self.connection.address {
                    addr.update(cx, |e, cx| e.set_value("", cx))
                }
            }
            Update::Refresh => self.pages.refresh(),
            Update::Patch(changes) => {
                self.families.invalidate();
                let waiting = self.waiting_replies();
                for (id, task) in changes {
                    if self.task_layout.is_some()
                        && !task.as_ref().is_some_and(|next| {
                            self.board
                                .tasks
                                .binary_search_by(|v| id.cmp(&v.key.id))
                                .ok()
                                .is_some_and(|i| {
                                    task_list::same_position(&self.board.tasks[i], next)
                                })
                        })
                    {
                        self.task_layout = None;
                    }
                    if task.as_ref().is_none_or(|t| t.permission.is_none()) {
                        self.connection.answering.retain(|k, _| k.id != id);
                    }
                    self.board.patch(&id, task);
                }
                self.resume_replies(waiting);
            }
            Update::Overview(mut overview) => {
                self.families.invalidate();
                for w in &mut self.board.spaces {
                    w.overview = overview
                        .as_mut()
                        .map(|map| map.remove(&w.id).unwrap_or_default());
                    if let Some(o) = &w.overview {
                        w.queued = o.queued;
                    }
                }
                self.pages.refresh_board();
            }
            Update::Board(board) => {
                let workspaces = board
                    .spaces
                    .iter()
                    .map(|w| client::Workspace {
                        id: w.id.clone(),
                        name: w.name.clone(),
                    })
                    .collect();
                self.set_workspaces(workspaces, cx);
                if let Some(key) = Key::from_path(&self.path)
                    && (self.board.space(&key.space).map(|w| &w.command_details)
                        != board.space(&key.space).map(|w| &w.command_details)
                        || self.board.space(&key.space).map(|w| &w.commands)
                            != board.space(&key.space).map(|w| &w.commands)
                        || self.board.mode_agent(&key).map(|a| &a.modes)
                            != board.mode_agent(&key).map(|a| &a.modes))
                    && let Some(thread) = self.threads.get(&key)
                    && let Some(editor) = &thread.editor
                {
                    editor.update(cx, |e, cx| {
                        thread.suggestions.apply(&board, &key, e);
                        cx.notify()
                    });
                }
                if let Some(id) = router::resolve(&self.path).workspace
                    && self.board.space(&id).is_some()
                    && board.space(&id).is_none()
                    && self.connection.signed
                    && self.connection.tx.is_some()
                {
                    self.resolve_workspace(id);
                }
                let waiting = self.waiting_replies();
                for (key, thread) in &mut self.threads {
                    if let Some(pending) = &thread.pending_pick {
                        let current = board
                            .space(&key.space)
                            .and_then(|s| s.current(&pending.change.agent));
                        if current.is_none_or(|a| pending.confirmed(a)) {
                            thread.pending_pick = None
                        }
                    }
                }
                if !board.has_archived {
                    self.archive.close();
                } else if self.archive.open
                    && self
                        .board
                        .spaces
                        .iter()
                        .map(|w| &w.id)
                        .ne(board.spaces.iter().map(|w| &w.id))
                {
                    self.load_archive();
                }
                self.connection
                    .answering
                    .retain(|k, _| board.task(k).is_some_and(|t| t.permission.is_some()));
                self.task_layout = None;
                self.board = board;
                self.families.invalidate();
                self.resume_replies(waiting);
                if self.popup == Some(Popup::Workspace)
                    && self.board.space(&self.workspace_menu.id).is_none()
                {
                    self.popup = None;
                }
            }
            Update::TeamSpaces(id, spaces, shares) => {
                if self.connection.team_id == id {
                    self.connection.shares.insert(id, shares);
                    self.connection.team_spaces = spaces;
                }
            }
            Update::Team(id, tasks) => {
                if self.connection.team_id == id {
                    self.connection.team_loaded = true;
                    self.connection.team_error.clear();
                    self.connection.team_tasks = tasks
                }
            }
            Update::TeamLost(id) => {
                self.reads = Default::default();
                self.pages.forget_team(&id);
                self.connection.previous_teams.remove(&id);
                self.history.forget_team(&id);
                let notice = self
                    .connection
                    .teams
                    .iter()
                    .find(|(key, _)| key == &id)
                    .map(|(_, name)| format!("You're no longer in {name}"))
                    .unwrap_or_else(|| "You're no longer in that team".into());
                self.connection.shares.remove(&id);
                self.connection.last_pages.remove(&id);
                self.connection.teams.retain(|(key, _)| key != &id);
                self.connection.team_sizes.remove(&id);
                self.connection.team_versions.remove(&id);
                if self.connection.last_team == id {
                    self.connection.last_team.clear()
                }
                if self.connection.team_id == id {
                    // A finder or context menu may still own a snapshot of shared tasks.
                    self.commands = None;
                    self.picked = None;
                    // Avoid putting a revoked route back into the tab's history.
                    self.path = "/tasks/active".into();
                    self.dismiss();
                    self.route_changed();
                    self.toast = Some(notice);
                }
            }
            Update::TeamError(id, error) => {
                if self.connection.team_id == id {
                    self.connection.team_error = error;
                }
            }
            Update::Teams(teams) => {
                self.connection.team_sizes.clear();
                self.connection.team_versions.clear();
                let teams: Vec<_> = teams
                    .into_iter()
                    .filter_map(|team| {
                        let (id, name) = (team.id?, team.name?);
                        if let Some(version) = team.version {
                            self.connection.team_versions.insert(id.clone(), version);
                        }
                        if let Some(count) = team.member_count {
                            self.connection.team_sizes.insert(id.clone(), count);
                        }
                        Some((id, name))
                    })
                    .collect();
                self.client.team = teams.first().map(|v| v.1.clone());
                self.connection.teams = teams;
            }
            Update::Links(key, links) => self.threads.entry(key).or_default().chat.links = links,
            Update::Plan(key, mut plan) => {
                let t = self.threads.entry(key).or_default();
                if let Some(next) = &mut plan {
                    next.collect(&t.messages);
                } else {
                    t.chat.plan_open = false;
                    t.chat.comment = None;
                }
                t.chat.plan = plan;
            }
            Update::ToolActivity(key, activity) => {
                if Key::from_path(&self.path).as_ref() == Some(&key)
                    && let Some(t) = self.threads.get_mut(&key)
                    && let Some(id) = activity["toolCallId"].as_str()
                {
                    t.trace.working.messages_changed();
                    t.trace.live.insert(id.to_owned(), activity);
                }
            }
            Update::People(people) => {
                for person in people {
                    if let Some(id) = person.id {
                        let name = if person.former == Some(true) {
                            "Former member".into()
                        } else {
                            person
                                .name
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| "Member".into())
                        };
                        self.connection
                            .people
                            .insert(id, (name, person.picture.unwrap_or_default()));
                    }
                }
            }
            Update::Feed(key, start, changes, activity) => {
                if self.connection.team_id.is_empty()
                    && !self.connection.user.is_empty()
                    && !self.connection.watching.contains(&key)
                {
                    let mut fetch = false;
                    if start == 0 {
                        self.connection.requested.clear();
                    }
                    for m in &changes {
                        if !m.user_id.is_empty()
                            && m.user_id != self.connection.user
                            && !self.connection.people.contains_key(&m.user_id)
                        {
                            fetch |= self.connection.requested.insert(m.user_id.clone());
                        }
                    }
                    if fetch {
                        self.dispatch(Command::People(key.clone()));
                    }
                }
                let saved = self.connection.drafts.take_queue(&key);
                let t = self.threads.entry(key.clone()).or_default();
                let restored = !saved.is_empty();
                t.chat.queue.restore(saved);
                let end = t.messages.len();
                if start <= end {
                    if end != start || !changes.is_empty() {
                        let anchor =
                            (!t.list.is_following_tail()).then(|| t.list.logical_scroll_top());

                        t.list.splice(start..end, changes.len());
                        if let Some(anchor) = anchor {
                            t.list.scroll_to(anchor)
                        }
                        if Key::from_path(&self.path).as_ref() == Some(&key) {
                            let mut updates =
                                announcements(&t.messages[start..], &changes, t.trace.received);
                            for (id, notice, _) in &mut updates {
                                if let Some(m) =
                                    changes.iter().find(|m| m.id == *id && m.agent.is_some())
                                {
                                    let who = crate::conversation::writer(
                                        self.board.space(&key.space),
                                        &self.registry,
                                        m,
                                    );
                                    *notice = format!("{who}. {notice}");
                                }
                            }
                            if !updates.is_empty() {
                                self.announcements = updates;
                            }
                        }
                        // A changed permission is a new decision, even if its message id survives.
                        for (old, new) in t.messages[start..].iter().zip(&changes) {
                            if old.id != new.id || old.metadata != new.metadata {
                                t.chat.reviewed.remove(&old.id);
                            }
                        }
                        t.replace_tail(start, changes);
                        let old = std::mem::take(&mut t.chat.badges);
                        let latest = t.chat.latest;
                        t.chat.fold(&t.messages);
                        for i in old
                            .keys()
                            .chain(t.chat.badges.keys())
                            .copied()
                            .chain(latest)
                            .chain(t.chat.latest)
                        {
                            if i < start {
                                t.list.remeasure_items(i..i + 1);
                            }
                        }
                        t.views.retain(|i, _| *i < start);
                    }
                    let received = t.chat.queue.receive(if restored {
                        &t.messages
                    } else {
                        &t.messages[start..]
                    });
                    t.trace.receive(activity);
                    let was = t.chat.queue.working;
                    t.update_working(&self.board, &key);
                    let working = t.chat.queue.working;
                    if received {
                        self.keep_queue(&key);
                    }
                    if !was && working {
                        self.flush_delayed(&key);
                    } else if !working && (was || restored) {
                        self.drain_reply(&key);
                    }
                }
            }
            Update::QueueResult(mut k, error) => {
                let moved = self.connection.moved.contains_key(&k);
                self.connection.resolve_key(&mut k);
                if let Some(t) = self.threads.get_mut(&k) {
                    let error = error.filter(|_| !t.chat.queue.echoed);
                    // A destination feed may have tried to drain while this
                    // head was still locked by the original request.
                    let follow = t.chat.queue.finish(error.is_none()) || (moved && error.is_none());
                    if let Some(error) = error {
                        self.toast = Some(format!(
                            "Delivery unconfirmed. Message kept in the queue. {error}"
                        ));
                    }
                    self.keep_queue(&k);
                    if follow {
                        self.drain_reply(&k);
                    }
                }
            }
            Update::QueueRefused(mut k, error) => {
                self.connection.resolve_key(&mut k);
                if let Some(t) = self.threads.get_mut(&k) {
                    let echoed = t.chat.queue.echoed;
                    let follow = t.chat.queue.refuse() || echoed;
                    if !echoed {
                        self.toast =
                            Some(format!("Not delivered. Message kept in the queue. {error}"));
                    }
                    self.keep_queue(&k);
                    if follow {
                        self.drain_reply(&k);
                    }
                }
            }
            Update::Suggestions(key, skills) => {
                let t = self.threads.entry(key.clone()).or_default();
                t.suggestions = skills;
                if let Some(editor) = &t.editor {
                    editor.update(cx, |e, cx| {
                        t.suggestions.apply(&self.board, &key, e);
                        cx.notify()
                    });
                }
            }
            Update::Answered(
                key,
                actions::Change::MoveToFork(_) | actions::Change::Move(_),
                result,
            ) => {
                self.connection.by_hand.remove(&key);
                self.fork_move_answered(&key, result)
            }
            Update::Answered(mut key, actions::Change::Deliver(mid), result) => {
                self.connection.resolve_key(&mut key);
                if let Some(thread) = self.threads.get_mut(&key) {
                    thread.delivering = false;
                    if result.is_ok()
                        && let Some(m) = thread.messages.iter_mut().find(|m| m.id == mid)
                    {
                        m.waiting = false;
                    }
                }
                if let Err(e) = result {
                    self.toast = Some(e.to_string());
                }
            }
            Update::Answered(key, change, result) => self.change_answered(&key, change, result),
            Update::Changed(key, path) => {
                self.pages.refresh_board();
                if Key::from_path(&self.path).as_ref() == Some(&key) {
                    self.visit(path)
                }
            }
            Update::Terminal(request, id) => {
                if request == self.request {
                    self.visit(format!("/sessions/{id}"));
                }
            }
            Update::SessionChanged(change) => {
                cx.emit(crate::screens::operations::SessionChanged(change))
            }
            Update::Machines(machines) => self.machines = Some(machines),
            Update::MachineChanged(machine) => self.refresh_launch_machine(&machine, cx),
            Update::Registry(agents) => {
                self.registry = agents;
                for t in self.threads.values_mut() {
                    t.trace.dirty = true;
                }
            }
            Update::Configured(key, error) => {
                if let Some(thread) = self.threads.get_mut(&key) {
                    if let Some(message) = error {
                        thread.pending_pick = None;
                        self.toast = Some(message)
                    } else if let Some(pending) = &mut thread.pending_pick {
                        pending.sending = false;
                    }
                }
            }
            Update::Yolo(k, value) => {
                if let Some(t) = self.board.tasks.iter_mut().find(|t| t.key == k) {
                    t.yolo = value;
                }
                self.toast = Some(
                    if value {
                        "YOLO active. Commands run without approval."
                    } else {
                        "YOLO disabled. Sensitive commands require approval."
                    }
                    .into(),
                );
            }
            Update::HandedOff(k) => {
                self.connection.drafts.write(&k, "");
                if let Some(t) = self.threads.get_mut(&k) {
                    t.sending = false;
                    t.empty = true;
                    t.staged = None;
                    if !t.uploads.is_empty() {
                        self.toast = Some("Files kept for your next message.".into());
                    }
                    if let Some(e) = &t.editor {
                        e.update(cx, |e, cx| {
                            e.allow_empty = false;
                            e.disabled = false;
                            e.set_value("", cx)
                        })
                    }
                }
            }
            Update::AnswerRefused(key, message, request) => {
                if self.connection.answering.get(&key) == Some(&(message, request)) {
                    self.connection.answering.remove(&key);
                }
            }
            Update::Failed(k, error) => {
                self.connection.busy = false;
                if let Some(k) = k
                    && let Some(t) = self.threads.get_mut(&k)
                {
                    t.sending = false;
                    if let Some(e) = &t.editor {
                        e.update(cx, |e, cx| {
                            e.disabled = false;
                            cx.notify()
                        })
                    }
                }
                self.toast = Some(error);
            }
            Update::Preview(k, serial, result) => {
                // Closing, navigating or opening another file retires this request.
                if let Some(FilePreview::Fetch {
                    key,
                    request,
                    error,
                    ..
                }) = &mut self.preview
                    && k == *key
                    && serial == *request
                {
                    match result {
                        Ok(display) => self.present_file(display),
                        Err(reason) => *error = Some(reason),
                    }
                }
            }
            Update::Notice(error) => self.toast = Some(error),
        }
    }
    pub(crate) fn invitation_server(&self, cx: &gpui::App) -> String {
        self.connection
            .address
            .as_ref()
            .map(|a| a.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }
    pub(crate) fn invitation_login(&mut self, token: &str, cx: &mut Context<Self>) {
        if !self.connection.signed && !token.is_empty() {
            self.login(Some(&format!("invitation#{token}")), cx)
        }
    }
    fn login(&mut self, provider: Option<&str>, cx: &mut Context<Self>) {
        if self.demo {
            self.connection.can_cancel = false;
            self.connection.secret = None;
            self.visit("/tasks/active".into());
            return;
        }
        if self.connection.busy {
            return;
        }
        let url = self
            .connection
            .address
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .trim()
            .to_string();
        if url.is_empty() {
            self.toast = Some("Enter the server URL".into());
            return;
        }
        let secret = self
            .connection
            .secret
            .as_ref()
            .map_or("", |e| e.read(cx).value().trim());
        if provider.is_none() && secret.is_empty() {
            self.toast = Some("Paste the root access token.".into());
            return;
        }
        self.connection.busy = true;
        self.toast = None;
        // Keep the draft for a retry on this server only.
        let secret = secret.to_owned();
        self.dispatch(if let Some(provider) = provider {
            Command::Browser(url, provider.into())
        } else {
            Command::Login(url, secret)
        })
    }
    pub(super) fn cancel_add(&mut self) -> bool {
        if self.connection.busy || !self.connection.can_cancel || self.connection.signed {
            return false;
        }
        self.connection.busy = true;
        if self.demo {
            self.connection.busy = false;
            self.connection.can_cancel = false;
            self.back(false);
            return true;
        }
        self.connection.cancelling = true;
        self.toast = None;
        self.connection.config = None;
        self.connection.secret = None;
        self.dispatch(Command::CancelAdd);
        true
    }
}

#[gpui::test]
fn team_menu_uses_the_address_before_the_first_team_read(cx: &mut gpui::TestAppContext) {
    let (app, view) = cx.add_window_view(|_, cx| {
        cx.set_reduce_motion(true);
        Desktop::new("/teams/sky".into(), false, false)
    });
    view.simulate_resize(gpui::size(px(1280.), px(860.)));
    let signed = |id: &str| {
        Update::Signed(
            "me".into(),
            "User".into(),
            client::api::Api::new("https://test.invalid").unwrap(),
            id.into(),
            Default::default(),
            None,
            vec!["teams".into()],
            None,
        )
    };
    let draw = |view: &mut gpui::VisualTestContext, team: Option<&str>| {
        view.update(|w, cx| {
            w.draw(cx).clear(cx);
            let d = app.read(cx);
            assert!(d.connection.teams.is_empty() && !d.connection.team_loaded);
            assert_eq!(d.connection.signed, team.is_some());
            if let Some(id) = team {
                assert_eq!(d.connection.team_id, id);
            }
        });
        assert!(view.debug_bounds("Analytics").is_none());
        assert!(view.debug_bounds("Add workspace").is_none());
        assert_eq!(view.debug_bounds("Tasks").is_some(), team.is_some());
        assert_eq!(view.debug_bounds("Pano").is_some(), team.is_some());
    };
    let click = |view: &mut gpui::VisualTestContext, label, path: &str| {
        let at = view.debug_bounds(label).unwrap().center();
        view.simulate_click(at, Default::default());
        view.update(|_, cx| assert_eq!(app.read(cx).path, path));
    };
    // The first profile has not answered yet, so the shell has no sidebar.
    draw(view, None);
    app.update(view, |d, cx| d.stream_update(signed("one"), cx));
    draw(view, Some("sky"));
    click(view, "Pano", "/teams/sky/pano");

    // A forwarded link while offline must change the scope immediately.
    app.update(view, |d, cx| {
        d.stream_update(Update::Disconnected, cx);
        d.visit(system::route("agentrq://teams/red/pano").unwrap());
        d.collapsed = true;
    });
    draw(view, Some("red"));
    click(view, "Tasks", "/teams/red/tasks/active");

    // A link arriving between profiles belongs to the incoming profile.
    app.update(view, |d, cx| {
        d.stream_update(Update::SignedOut(false), cx);
        d.visit(system::route("agentrq-tauri://teams/blue").unwrap());
    });
    draw(view, None);
    app.update(view, |d, cx| d.stream_update(signed("two"), cx));
    draw(view, Some("blue"));
    click(view, "Pano", "/teams/blue/pano");
}

#[gpui::test]
fn team_switcher_preserves_order_and_replaces_counts(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), true, false));
    app.update(cx, |t, cx| {
        let rows = serde_json::from_value(serde_json::json!([
            {"id":"aa","name":"Zeta","memberCount":3,"version":42},
            {"id":"bb","name":"Alpha"},
            {"id":"incomplete","memberCount":8}
        ]))
        .unwrap();
        t.receive(Update::Teams(rows), cx);
        assert_eq!(t.connection.teams.len(), 2);
        assert_eq!(t.client.team.as_deref(), Some("Zeta"));
        assert_eq!(t.connection.team_sizes.len(), 1);
        assert_eq!(t.connection.team_sizes["aa"], 3);
        assert_eq!(t.connection.team_versions["aa"], 42);
        t.receive(Update::Teams(vec![]), cx);
        assert!(t.connection.team_sizes.is_empty());
        assert!(t.client.team.is_none());
    });
}

#[gpui::test]
fn losing_team_access_drops_only_that_teams_pages(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/settings".into(), true, false));
    app.update(cx, |t, cx| {
        t.visit("/teams/red/projects".into());
        t.visit("/teams/blue/tasks/completed".into());
        t.visit("/teams/blue/tasks/active".into());
        t.visit("/teams/blue/kanban".into());
        t.back(false);
        let rows = t.board.tasks.clone();
        t.receive(Update::Team("blue".into(), rows.clone()), cx);
        t.picked = rows.first().cloned();
        t.popup = Some(Popup::Task);
        t.receive(Update::TeamLost("red".into()), cx);
        assert!(!t.connection.team_tasks.is_empty());
        assert_eq!(t.team(), "/teams/blue");
        assert!(!t.connection.shares.contains_key("red"));
        assert!(!t.connection.last_pages.contains_key("red"));
        assert_eq!(t.next_team().unwrap().0, "blue");
        t.receive(Update::TeamLost("blue".into()), cx);
        assert_eq!(t.path, "/tasks/active");
        assert!(t.connection.team_id.is_empty());
        assert!(t.connection.last_team.is_empty());
        assert_eq!(t.toast.as_deref(), Some("You're no longer in Observatory"));
        assert!(t.connection.teams.is_empty());
        t.receive(Update::Team("blue".into(), rows), cx);
        assert!(t.connection.team_tasks.is_empty() && t.connection.team_spaces.is_empty());
        assert!(t.popup.is_none() && t.picked.is_none());
        assert!(!t.history.travel(&mut t.path, true));
        assert!(t.history.travel(&mut t.path, false));
        assert_eq!(t.path, "/settings");
    })
}

#[gpui::test]
fn expired_profiles_resume_their_own_editor(cx: &mut gpui::TestAppContext) {
    use crate::drafts::Drafts;
    use client::{api::Api, local::Local};
    let root = std::env::temp_dir().join(format!("resume-{}", getrandom::u64().unwrap()));
    let (events, _) = async_channel::unbounded();
    let route = "/tasks/active/w3/t3";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    let sign = |id: &str| {
        let server = "https://test.invalid";
        let local = Local::open(&root, id, server, "user", "").unwrap();
        Update::Signed(
            "me".into(),
            "User".into(),
            Api::new(server).unwrap(),
            id.into(),
            Drafts::start(local, events.clone()),
            None,
            vec![],
            None,
        )
    };
    for (id, value) in [("first", "unfinished"), ("second", "independent")] {
        cx.update(|w, cx| {
            app.update(cx, |d, cx| {
                d.receive(sign(id), cx);
                d.visit(route.into());
                d.board = Board::demo();
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let field = app.read(cx).threads[&key].editor.clone().unwrap();
            assert!(field.read(cx).value().is_empty());
            w.focus(&field.focus_handle(cx), cx);
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(
            &value
                .chars()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(" "),
        );
        cx.update(|w, cx| {
            assert_eq!(
                app.read(cx).threads[&key]
                    .editor
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .value(),
                value
            );
            app.update(cx, |d, cx| {
                d.receive(Update::SignedOut(true), cx);
                assert!(d.threads.is_empty());
                assert_eq!(d.path, "/tasks/active");
                d.receive(sign(id), cx);
                assert_eq!(d.path, route);
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let restored = app.read(cx).threads[&key].editor.clone().unwrap();
            assert_eq!(restored.read(cx).value(), value);
            app.update(cx, |d, cx| d.receive(Update::SignedOut(false), cx));
        });
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn moved_workspace_opens_only_in_the_destination_account(cx: &mut gpui::TestAppContext) {
    let (app, win) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    for (profile, account, expected) in [
        ("other", "south", "/tasks/active"),
        ("home", "north", "/tasks/active"),
        ("home", "south", "/workspaces/w1?moved=w1"),
    ] {
        win.update(|_, cx| {
            app.update(cx, |t, cx| {
                t.connection.moved_workspace = Some(("home".into(), "south".into(), "w1".into()));
                t.receive(Update::SignedOut(false), cx);
                let server = "https://test.invalid";
                t.receive(
                    Update::Signed(
                        "user".into(),
                        "User".into(),
                        client::api::Api::new(server)
                            .unwrap()
                            .for_account(Some(account)),
                        profile.into(),
                        Default::default(),
                        None,
                        vec![],
                        None,
                    ),
                    cx,
                );
                assert_eq!(t.path, expected);
                assert!(t.connection.moved_workspace.is_none());
            })
        });
    }
}

#[gpui::test]
fn moved_account_opens_only_in_the_destination_account(cx: &mut gpui::TestAppContext) {
    let (app, win) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    for (profile, account, expected) in [
        ("other", "south", "/tasks/active"),
        ("home", "north", "/tasks/active"),
        (
            "home",
            "south",
            "/settings?tab=addon-authn-organization&moved=all",
        ),
    ] {
        win.update(|_, cx| {
            app.update(cx, |t, cx| {
                t.connection.moved_account =
                    Some(("home".into(), "south".into(), vec!["Lab".into()]));
                t.receive(Update::SignedOut(false), cx);
                let server = "https://test.invalid";
                t.receive(
                    Update::Signed(
                        "user".into(),
                        "User".into(),
                        client::api::Api::new(server)
                            .unwrap()
                            .for_account(Some(account)),
                        profile.into(),
                        Default::default(),
                        None,
                        vec![],
                        None,
                    ),
                    cx,
                );
                assert_eq!(t.path, expected);
                assert!(t.connection.moved_account.is_none());
                assert_eq!(
                    t.take_arrival(),
                    expected
                        .contains("moved=all")
                        .then(|| vec!["Lab".to_owned()])
                );
                assert!(t.take_arrival().is_none());
            })
        });
    }
}

#[gpui::test]
fn queued_replies_follow_wait_for_the_agent_and_are_never_lost(cx: &mut gpui::TestAppContext) {
    use crate::{conversation::Delayed, drafts::Drafts};
    use client::local::Local;
    let root = std::env::temp_dir().join(format!("unsent-{}", getrandom::u64().unwrap()));
    let open = || Local::open(&root, "default", "https://test.invalid", "user", "").unwrap();
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let (tx, rx) = async_channel::unbounded();
            d.connection.tx = Some(tx);
            d.connection.drafts = Drafts::start(open(), async_channel::unbounded().0);
            d.demo = false;
            let sent = || match rx.try_recv() {
                Ok(Command::Queued(_, text, _, id)) => Some((text, id)),
                _ => None,
            };
            let hold = |d: &mut Desktop, text: &str, cx: &mut Context<Desktop>| {
                d.threads.get_mut(&key).unwrap().chat.delayed = Some(Delayed {
                    text: text.into(),
                    files: vec![],
                    seconds: cx.new(|_| crate::conversation::Seconds(9)),
                    _timer: gpui::Task::ready(()),
                });
                d.keep_queue(&key);
            };

            use client::api::Error;
            use client::live::DetailRead;
            let gone = DetailRead::failure(&Error::Http(404, serde_json::Value::Null));
            assert_eq!(gone, DetailRead::Gone);
            let failed = DetailRead::failure(&Error::Timeout);
            assert_eq!(failed, DetailRead::Failed("request timed out".into()));
            for read in [
                Some(gone),
                None,
                Some(failed.clone()),
                None,
                Some(DetailRead::Loaded),
            ] {
                d.receive(Update::TaskRead(key.clone(), read.clone()), cx);
                assert_eq!(d.threads[&key].load, read);
            }
            d.receive(
                Update::TaskRead(key.clone(), Some(DetailRead::DatabaseAway)),
                cx,
            );
            assert!(d.threads[&key].database_away);
            assert_eq!(d.threads[&key].load, Some(DetailRead::Loaded));
            d.receive(Update::TaskRead(key.clone(), Some(failed)), cx);
            assert!(!d.threads[&key].database_away);
            assert_eq!(d.threads[&key].load, Some(DetailRead::Loaded));
            d.receive(Update::AgentSession(key.id.clone(), true), cx);
            assert!(d.connection.resuming.contains(&key.id));
            d.receive(Update::AgentSession(key.id.clone(), false), cx);
            assert!(d.connection.resuming.is_empty());
            d.receive(Update::AgentSession(key.id.clone(), true), cx);
            d.receive(Update::Disconnected, cx);
            assert!(d.connection.resuming.is_empty());
            d.queue_reply(&key, "offline".into(), vec![], cx);
            assert!(sent().is_none());
            d.receive(Update::Reconnected, cx);
            // One behind another follows it, with a name of its own.
            d.queue_reply(&key, "first".into(), vec![], cx);
            d.queue_reply(&key, "second".into(), vec![], cx);
            let first = sent().unwrap();
            assert!(sent().is_none());
            d.receive(Update::QueueResult(key.clone(), None), cx);
            let second = sent().unwrap();
            assert_eq!((&*first.0, &*second.0), ("first", "second"));
            assert_ne!(first.1, second.1);
            d.receive(Update::QueueResult(key.clone(), Some("offline".into())), cx);
            assert!(sent().is_none(), "a failure is not retried at once");

            // It is retried, under the same name, when the agent is back.
            let board = |connected| {
                let mut board = Board::demo();
                board.spaces[0].connected = connected;
                board
            };
            d.receive(Update::Board(board(false)), cx);
            assert!(sent().is_none());
            d.receive(Update::Board(board(true)), cx);
            assert_eq!(sent().unwrap(), second);
            d.receive(Update::QueueResult(key.clone(), None), cx);

            // A countdown that ends with the agent gone is still delivered.
            d.receive(Update::Board(board(false)), cx);
            hold(d, "held", cx);
            d.flush_delayed(&key);
            assert_eq!(sent().unwrap().0, "held");
            d.receive(Update::QueueResult(key.clone(), None), cx);
            d.receive(Update::Board(board(true)), cx);

            // Leaving the account sends what is counting down first.
            hold(d, "leaving", cx);
            d.leave(Command::Logout);
            assert_eq!(sent().unwrap().0, "leaving");
            assert!(matches!(rx.try_recv(), Ok(Command::Logout)));
            // Until the worker has left, a command would reach the next account.
            d.dispatch(Command::Yolo(key.clone(), true));
            d.dispatch(Command::Permission(
                key.clone(),
                "m".into(),
                "r".into(),
                true,
            ));
            assert!(rx.try_recv().is_err());
            d.dispatch(Command::Activate("other".into()));
            assert!(matches!(rx.try_recv(), Ok(Command::Activate(_))));
            // A second sign-out would be the next account's.
            d.dispatch(Command::Logout);
            assert!(rx.try_recv().is_err());

            // The server could not be reached: what was dropped goes again.
            d.queue_reply(&key, "meanwhile".into(), vec![], cx);
            assert!(rx.try_recv().is_err());
            let before = d.threads[&key].chat.queue.items.len();
            d.receive(Update::StillSigned, cx);
            assert_eq!(d.threads[&key].chat.queue.items.len(), before);
            assert_eq!(d.toast.as_deref(), Some(STILL_SIGNED));
            let again: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
                .filter_map(|c| match c {
                    Command::Queued(_, text, ..) => Some(text),
                    _ => None,
                })
                .collect();
            assert_eq!(again, ["leaving"]);
            d.threads
                .get_mut(&key)
                .unwrap()
                .chat
                .queue
                .items
                .truncate(1);

            // What never got there is still queued after the session ends.
            d.queue_reply(&key, "behind".into(), vec![], cx);
            hold(d, "counting", cx);
            d.receive(Update::SignedOut(true), cx);
        });
    });
    let local = open();
    // It is queued, not poured back into the composer's draft.
    assert!(!local.settings.drafts.contains_key("w0:t0"));
    let queued: Vec<_> = local.settings.queues["w0:t0"]
        .iter()
        .map(|item| item["text"].as_str().unwrap())
        .collect();
    assert_eq!(queued, ["leaving", "behind", "counting"]);
    // The next session puts them back and sends the first again under its name.
    let name = local.settings.queues["w0:t0"][0]["key"].clone();
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            let (tx, rx) = async_channel::unbounded();
            d.connection.tx = Some(tx);
            d.connection.drafts = Drafts::start(local, async_channel::unbounded().0);
            d.board = Board::demo();
            d.receive(
                Update::Feed(key.clone(), 0, vec![Default::default()], Default::default()),
                cx,
            );
            assert_eq!(d.threads[&key].chat.queue.items.len(), 3);
            let sent = std::iter::from_fn(|| rx.try_recv().ok())
                .find_map(|c| match c {
                    Command::Queued(_, text, _, id) => Some((text, id)),
                    _ => None,
                })
                .unwrap();
            assert_eq!((&*sent.0, &*sent.1), ("leaving", name.as_str().unwrap()));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn signing_out_asks_first_when_it_deletes_messages(cx: &mut gpui::TestAppContext) {
    use crate::drafts::{Drafts, Saved};
    use client::local::Local;
    let root = std::env::temp_dir().join(format!("ask-{}", getrandom::u64().unwrap()));
    let open = |account| {
        let local = Local::open(&root, "default", "https://test.invalid", "user", account);
        Drafts::start(local.unwrap(), async_channel::unbounded().0)
    };
    let saved = |text: &str| Saved {
        key: text.into(),
        text: text.into(),
        files: vec![],
        held: true,
    };
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let other = Key {
        id: "elsewhere".into(),
        ..key.clone()
    };
    // One for a task not opened yet, and one in another account of theirs.
    for account in ["", "studio"] {
        open(account).write_queue(&other, vec![saved("waiting")]);
    }
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let rx = d.connection.record_commands();
            d.connection.drafts = open("");
            d.threads
                .get_mut(&key)
                .unwrap()
                .chat
                .queue
                .restore(vec![saved("on screen")]);
            d.ask_logout(false);
            assert!(matches!(d.popup, Some(Popup::Logout(3, false))));
            assert!(rx.try_recv().is_err() && !d.connection.leaving);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    let submit = cx.debug_bounds("confirmation-submit").unwrap();
    cx.simulate_click(submit.center(), Default::default());
    cx.update(|_, cx| {
        app.update(cx, |d, _| {
            assert!(d.popup.is_none() && d.connection.leaving);
            // Nothing waiting: nothing to ask.
            d.connection.leaving = false;
            d.threads.clear();
            d.connection.drafts = Default::default();
            let rx = d.connection.record_commands();
            d.ask_logout(true);
            assert!(d.popup.is_none());
            assert!(matches!(rx.try_recv(), Ok(Command::Logout)));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn adding_a_blank_profile_starts_at_server_selection(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), false, false));
    app.update(cx, |d, cx| {
        let addr = cx.new(|cx| Editor::new(Mode::Field, "server", theme::LIGHT, cx));
        addr.update(cx, |e, cx| e.set_value("https://a.test", cx));
        d.connection.address = Some(addr.clone());
        d.connection.config = Some(client::routes::GetAuthConfigReply {
            root_login_enabled: Some(true),
            ..Default::default()
        });
        d.connection.signup = true;
        d.receive(Update::SignedOut(false), cx);
        d.receive(Update::Profiles(String::new(), vec![], false), cx);
        assert!(addr.read(cx).value().is_empty());
        assert!(d.connection.config.is_none());
        assert!(!d.connection.signup);
    });
}

#[gpui::test]
fn failed_login_keeps_the_token_only_on_the_same_server(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/login".into(), false, false));
    app.update(cx, |d, cx| {
        let addr = cx.new(|cx| Editor::new(Mode::Field, "server", theme::LIGHT, cx));
        addr.update(cx, |e, cx| e.set_value("https://a.test", cx));
        d.connection.address = Some(addr);
        d.connection.secret = Some(cx.new(|cx| {
            let mut v = Editor::secret("Token", theme::LIGHT, cx);
            v.set_value(" retry ", cx);
            v
        }));
        let (tx, rx) = async_channel::unbounded();
        d.connection.tx = Some(tx);
        d.login(None, cx);
        assert!(matches!(rx.try_recv(),Ok(Command::Login(_,s)) if s=="retry"));
        d.receive(Update::LoginEnded(Some("Disconnected".into())), cx);
        d.receive(Update::Profiles("https://a.test".into(), vec![], false), cx);
        assert_eq!(
            d.connection.secret.as_ref().unwrap().read(cx).value(),
            " retry "
        );
        d.receive(Update::Profiles("https://b.test".into(), vec![], false), cx);
        assert!(d.connection.secret.is_none());
    });
}

#[test]
#[ignore = "requires a pinned server with an offline agent task and self-learning note"]
fn pinned_offline_board() {
    let (k, board, feed) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(worker::offline_board())
        .unwrap();
    let path = format!("/workspaces/{}/board/chat/{}", k.space, k.id);
    let mut cx = ui::headless::context();
    let window = cx
        .open_window(gpui::size(px(1280.), px(820.)), |_, cx| {
            cx.new(|cx| {
                let mut d = Desktop::new(path, true, false);
                d.receive(Update::Board(board), cx);
                d.receive(feed, cx);
                d
            })
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |view, w, cx| {
        w.draw(cx).clear(cx);
        let app = view.downcast::<Desktop>().ok().unwrap();
        let d = app.read(cx);
        let t = &d.threads[&k];
        assert!(d.board.replies(&k, false).offline);
        assert!(!t.chat.queue.working);
        assert!(t.messages[0].note.is_some());
        assert!(t.messages[0].metadata["transitions"][0]["toState"].is_string());
        assert!(t.editor.as_ref().unwrap().read(cx).disabled);
    })
    .unwrap();
}

#[cfg(feature = "preview")]
#[path = "smoke.rs"]
pub mod smoke;

#[gpui::test]
fn rendering_a_disconnected_view_never_starts_a_worker(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/login".into(), false, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let c = &app.read(cx).connection;
        assert!(c.address.is_some());
        assert!(c.tx.is_none() && c.pump.is_none());
    });
}

// Feed updates replace a suffix. A reconnect, edit or scroll must not replay
// messages. On first load only pending questions need immediate attention.
fn announcements(
    old: &[Message],
    changes: &[Message],
    loaded: bool,
) -> Vec<(String, String, bool)> {
    let mut known: HashSet<_> = old.iter().map(|m| m.id.as_str()).collect();
    changes
        .iter()
        .filter_map(|m| {
            if m.mine || m.id.is_empty() || !known.insert(&m.id) || m.metadata["type"] == "draft" {
                return None;
            }
            let kind = m.metadata["type"].as_str();
            let question = matches!(kind, Some("permission_request" | "elicitation_request"));
            let text = if question {
                if m.metadata["status"] != "pending" {
                    return None;
                }
                if let Some(content::activity::Activity::Permission { tool, .. }) = &m.activity {
                    format!("Permission requested for {tool}. Review before allowing.")
                } else {
                    format!("Question from agent. {}", m.text)
                }
            } else if loaded && !m.text.trim().is_empty() {
                format!("New message. {}", m.text)
            } else if loaded && !m.files.is_empty() {
                format!("New message with {} attachments", m.files.len())
            } else {
                return None;
            };
            Some((m.id.clone(), text.chars().take(512).collect(), question))
        })
        .collect()
}

#[test]
fn feed_announces_once_without_reading_history_or_permission_arguments() {
    let message = |id: &str, kind: &str| {
        crate::records::message(
            serde_json::from_value(serde_json::json!({
                "id": id, "sender":"agent", "text":"hello", "metadata":{
                    "type":kind, "status":"pending", "toolName":"Read", "inputPreview":"private"
                }
            }))
            .unwrap(),
        )
    };
    let mut batch = vec![
        message("a", "text"),
        message("b", "permission_request"),
        message("a", "text"),
        message("d", "draft"),
    ];
    let initial = announcements(&[], &batch, false);
    assert_eq!(initial.len(), 1);
    assert!(initial[0].2 && initial[0].1.contains("Read") && !initial[0].1.contains("private"));
    assert_eq!(announcements(&[], &batch, true).len(), 2);
    assert!(announcements(&batch, &batch, true).is_empty());
    batch[0].mine = true;
    batch[2].mine = true;
    batch[1].metadata["status"] = "answered".into();
    assert!(announcements(&[], &batch, true).is_empty());
}

#[gpui::test]
fn cancel_discards_only_an_unfinished_add(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), false, false));
    app.update(cx, |d, cx| {
        let (tx, rx) = async_channel::unbounded();
        d.connection.tx = Some(tx);
        assert!(!d.cancel_add());
        d.receive(Update::CanCancel(true), cx);
        d.connection.secret = Some(cx.new(|cx| {
            let mut v = Editor::secret("Token", theme::LIGHT, cx);
            v.set_value("retry", cx);
            v
        }));
        d.connection.busy = true;
        assert!(!d.cancel_add());
        d.connection.busy = false;
        assert!(d.cancel_add());
        assert!(d.connection.secret.is_none());
        assert!(!d.cancel_add());
        assert!(matches!(rx.try_recv(), Ok(Command::CancelAdd)));
        assert!(rx.is_empty());
        d.receive(Update::CanCancel(false), cx);
        assert!(!d.connection.busy);
        assert!(!d.cancel_add());
    });
}

#[gpui::test]
fn late_results_cannot_restore_removed_profiles_or_overwrite_clock_changes(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), true, false));
    app.update(cx, |d, cx| {
        let id = "other".to_string();
        let account = d.connection.profiles[0].account.clone().unwrap();
        d.receive(Update::Identity(id.clone(), account.clone()), cx);
        assert_eq!(d.connection.profiles[1].account.as_ref(), Some(&account));
        d.receive(Update::ProfileExpired(id.clone()), cx);
        assert!(!d.connection.live.contains(&id));
        assert_eq!(d.connection.profiles[1].account.as_ref(), Some(&account));
        d.connection.leaving = true;
        d.receive(Update::Identity(id.clone(), account.clone()), cx);
        assert!(!d.connection.live.contains(&id));
        d.connection.leaving = false;
        d.receive(Update::Removed(id.clone()), cx);
        d.receive(Update::Identity(id.clone(), account), cx);
        assert!(!d.connection.live.contains(&id));
        assert_eq!(d.connection.profiles.len(), 1);
        d.receive(Update::Clock("24h".into()), cx);
        d.receive(Update::Clock("12h".into()), cx);
        assert!(cx.global::<AccountClock>().0);
        d.receive(Update::SignedOut(false), cx);
        assert!(!cx.has_global::<AccountClock>());
    });
}
#[gpui::test]
fn invitation_logout_cannot_move_a_private_link_to_another_server(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/organization-invitation#sample".into(), false, false));
    app.update(cx, |d, cx| {
        d.connection.invitation_origin = Some("https://a.test/".into());
        d.receive(Update::SignedOut(false), cx);
        d.receive(Update::Profiles("https://a.test".into(), vec![], false), cx);
        assert_eq!(d.path, "/organization-invitation#sample");
        d.receive(Update::Profiles("https://b.test".into(), vec![], false), cx);
        assert_eq!(d.path, "/tasks/active");
        assert!(d.connection.invitation_origin.is_none());
    });
}

#[gpui::test]
fn sidebar_reuses_groups_and_refreshes_fallbacks_on_live_changes(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), true, false));
    app.update(cx, |d, cx| {
        let mut board = Board::demo();
        board.tasks.truncate(1);
        d.receive(Update::Board(board), cx);
        let current = |d: &mut Desktop| {
            let root = d.families.groups(&d.board)[0][0];
            d.board.member(root).1.map(|t| t.key.id.clone())
        };
        assert_eq!(current(d).as_deref(), Some("t0"));
        let first = d.families.groups(&d.board).as_ptr();
        assert_eq!(first, d.families.groups(&d.board).as_ptr());

        // Same task count and ID, different eligibility for the parent row.
        let mut changed = d.board.tasks[0].clone();
        changed.status = "completed".into();
        d.receive(Update::Patch(vec![("t0".into(), Some(changed))]), cx);
        assert_eq!(current(d), None);

        d.receive(Update::Board(Board::demo()), cx);
        d.receive(Update::Overview(Some(HashMap::new())), cx);
        assert_eq!(current(d), None);
        d.receive(Update::Overview(None), cx);
        assert_eq!(current(d).as_deref(), Some("t0"));
        d.board.spaces.push(Space {
            id: "new".into(),
            ..Default::default()
        });
        assert_eq!(d.families.groups(&d.board).len(), 2);
    });
}

#[gpui::test]
fn authentication_links_select_the_right_form_cold_and_warm(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let app = cx.new(|_| Desktop::new("/signup".into(), false, false));
    app.update(cx, |d, cx| {
        assert!(d.connection.signup);
        d.receive(Update::Profiles("https://a.test".into(), vec![], false), cx);
        assert!(d.connection.signup);
        d.visit("/login".into());
        assert!(!d.connection.signup);
        d.visit("/signup".into());
        assert!(d.connection.signup);
        d.connection.signed = true;
        d.route_changed();
        assert_eq!(d.path, "/tasks/active");
    });
}

#[gpui::test]
fn archived_reply_stays_held_across_reconnect_and_restart(cx: &mut gpui::TestAppContext) {
    use crate::drafts::Drafts;
    use client::local::Local;
    let root = std::env::temp_dir().join(format!("held-{}", getrandom::u64().unwrap()));
    let open = || {
        Drafts::start(
            Local::open(&root, "default", "https://test.invalid", "user", "").unwrap(),
            async_channel::unbounded().0,
        )
    };
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, view) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    app.update(view, |d, cx| {
        d.demo = false;
        d.connection.drafts = open();
        let rx = d.connection.record_commands();
        let sent = || {
            std::iter::from_fn(|| rx.try_recv().ok()).find_map(|c| match c {
                Command::Queued(_, text, _, id) => Some((text, id)),
                _ => None,
            })
        };
        d.threads.entry(key.clone()).or_default().chat.queue.working = false;
        d.enqueue(&key, "Unsent **reply**".into(), vec![]);
        let (text, id) = sent().unwrap();
        let reason = "workspace is archived and read-only";
        d.receive(Update::QueueRefused(key.clone(), reason.into()), cx);
        assert_eq!(
            d.toast.as_deref(),
            Some("Not delivered. Message kept in the queue. workspace is archived and read-only")
        );
        d.receive(Update::Disconnected, cx);
        d.receive(Update::Reconnected, cx);
        d.drain_reply(&key);
        assert!(sent().is_none());
        d.threads.clear();
        d.connection.drafts = Drafts::default();
        d.connection.drafts = open();
        d.receive(
            Update::Feed(key.clone(), 0, vec![Default::default()], Default::default()),
            cx,
        );
        d.drain_reply(&key);
        assert!(sent().is_none());
        let q = &d.threads[&key].chat.queue;
        assert_eq!(q.visible().len(), 1);
        let item = &q.visible()[0];
        assert!(item.held && item.key == id && item.text == text);
        d.connection.drafts = Drafts::default();
        d.board.archived.insert(key.space.clone());
        d.connection.signed = true;
        d.receive(
            Update::TaskRead(key.clone(), Some(client::live::DetailRead::Loaded)),
            cx,
        );
        cx.notify();
    });
    view.simulate_resize(gpui::size(px(1200.), px(900.)));
    view.update(|w, cx| w.draw(cx).clear(cx));
    assert!(view.debug_bounds("outgoing-0").is_some());
    assert!(view.debug_bounds("Send Now").is_none());
    let copy = view.debug_bounds("copy-button").unwrap().center();
    view.simulate_click(copy, Default::default());
    view.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("Unsent **reply**")
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn archived_composer_keeps_a_copyable_draft(cx: &mut gpui::TestAppContext) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, view) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    view.simulate_resize(gpui::size(px(1200.), px(900.)));
    let draft = "Unsent **draft**\nKeep this line.";
    view.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let editor = d.threads[&key].editor.as_ref().unwrap();
            editor.update(cx, |e, cx| e.set_value(draft, cx));
            d.board.archived.insert(key.space.clone());
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    assert!(view.debug_bounds("task-composer").is_none());
    let copy = view.debug_bounds("copy-button").unwrap().center();
    view.simulate_click(copy, Default::default());
    view.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(draft)
        );
        assert_eq!(
            app.read(cx).threads[&key]
                .editor
                .as_ref()
                .unwrap()
                .read(cx)
                .value(),
            draft
        );
    });
}

#[gpui::test]
fn immediate_reply_retries_under_the_same_key_without_overwriting_next_draft(
    cx: &mut gpui::TestAppContext,
) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.simulate_resize(gpui::size(px(1300.), px(800.)));
    let rx = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let rx = app.update(cx, |d, _| {
            d.demo = false;
            d.connection.offline = false;
            d.connection.signed = true;
            d.threads.get_mut(&key).unwrap().load = Some(client::live::DetailRead::Loaded);
            d.board.spaces[0].send_delay = 0;
            d.threads.get_mut(&key).unwrap().chat.queue.working = false;
            d.connection.record_commands()
        });
        w.focus(
            &app.read(cx).threads[&key]
                .editor
                .as_ref()
                .unwrap()
                .focus_handle(cx),
            cx,
        );
        w.draw(cx).clear(cx);
        rx
    });
    let sent = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|cmd| match cmd {
                Command::Queued(k, text, _, id) => Some((k, text, id)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    cx.simulate_keystrokes("o n e ctrl-enter t w o");
    let first = sent();
    assert_eq!(first.len(), 1);
    assert_eq!((&first[0].0, first[0].1.as_str()), (&key, "one"));
    assert!(!first[0].2.is_empty());
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.receive(Update::Disconnected, cx);
            d.receive(
                Update::QueueResult(key.clone(), Some("lost connection".into())),
                cx,
            );
            assert!(d.toast.as_deref().unwrap().contains("kept in the queue"));
            assert_eq!(d.threads[&key].chat.queue.items.len(), 1);
            assert!(sent().is_empty());
            d.receive(Update::Reconnected, cx);
            d.drain_reply(&key);
            d.drain_reply(&key);
            assert_eq!(sent(), first);
            d.receive(Update::QueueResult(key.clone(), None), cx);
            let thread = &d.threads[&key];
            assert!(thread.chat.queue.items.is_empty());
            assert_eq!(thread.editor.as_ref().unwrap().read(cx).value(), "two");
        })
    });
}

#[gpui::test]
fn a_queue_goes_on_when_nothing_was_running_and_after_an_outage(cx: &mut gpui::TestAppContext) {
    use crate::shell::actions::Change;
    use client::api::Error;
    let key = Key::from_path("/tasks/active/w0/t0").unwrap();
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/tasks/active/w0/t0".into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let rx = d.connection.record_commands();
            d.demo = false;
            let sent = || {
                std::iter::from_fn(|| rx.try_recv().ok())
                    .filter_map(|c| match c {
                        Command::Queued(_, text, ..) => Some(text),
                        Command::Change(_, change) => Some(format!("{change:?}")),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let refusal = |why: &str| Err(Error::Http(409, serde_json::json!({"error":why})));
            let working = |d: &mut Desktop, on| {
                d.threads.get_mut(&key).unwrap().chat.queue.working = on;
            };
            let state = |d: &Desktop| {
                let q = &d.threads[&key].chat.queue;
                q.items.iter().map(|p| p.held).collect::<Vec<_>>()
            };
            sent();

            // The agent ended its turn without a word: what waits for the end
            // goes, and the same turn is not taken for a running one again.
            working(d, true);
            d.enqueue(&key, "one".into(), vec![]);
            assert!(sent().is_empty());
            let nothing = "the agent has nothing running for this task";
            d.receive(
                Update::Answered(key.clone(), Change::EndTurn, refusal(nothing)),
                cx,
            );
            assert_eq!(sent(), ["one"]);
            let t = d.threads.get_mut(&key).unwrap();
            assert!(!t.turn_active(true, true));
            t.append(crate::model::Message {
                id: "next".into(),
                mine: true,
                ..Default::default()
            });
            assert!(t.turn_active(true, true), "a new turn counts again");
            d.receive(Update::QueueResult(key.clone(), None), cx);

            // A refused Stop lets go of what it held, and only of that.
            working(d, true);
            d.enqueue(&key, "kept".into(), vec![]);
            d.stop_turn(&key);
            d.stop_turn(&key);
            assert_eq!(sent(), ["Stop"], "one Stop at a time");
            d.receive(Update::Answered(key.clone(), Change::Stop, Ok(())), cx);
            d.enqueue(&key, "two".into(), vec![]);
            d.stop_turn(&key);
            assert_eq!(state(d), [true, true]);
            d.receive(
                Update::Answered(key.clone(), Change::Stop, refusal("cannot")),
                cx,
            );
            assert_eq!(state(d), [true, false]);
            d.stop_turn(&key);
            d.receive(
                Update::Answered(key.clone(), Change::Stop, Err(Error::Timeout)),
                cx,
            );
            assert_eq!(state(d), [true, true], "it may have stopped");
            d.threads.get_mut(&key).unwrap().chat.queue.items.clear();
            sent();

            // One that could not be delivered goes ahead of the next, and by
            // itself once the connection is back.
            working(d, false);
            d.enqueue(&key, "lost".into(), vec![]);
            d.receive(Update::QueueResult(key.clone(), Some("offline".into())), cx);
            assert_eq!(sent(), ["lost"]);
            d.enqueue(&key, "after".into(), vec![]);
            assert_eq!(sent(), ["lost"]);
            d.receive(Update::QueueResult(key.clone(), Some("offline".into())), cx);
            d.receive(Update::Reconnected, cx);
            assert_eq!(sent(), ["lost"]);

            // A second click makes no second fork, until the first is answered.
            d.fork_task(&key, "m");
            d.fork_task(&key, "m");
            assert_eq!(sent(), ["Fork(\"m\")"]);
            d.receive(
                Update::Answered(key.clone(), Change::Fork("m".into()), Err(Error::Timeout)),
                cx,
            );
            d.fork_task(&key, "m");
            assert_eq!(sent().len(), 1);

            // A title that could not be saved is there to try again.
            let rename = Change::Rename("Typed".into());
            d.receive(
                Update::Answered(key.clone(), rename.clone(), refusal("no")),
                cx,
            );
            assert_eq!(d.title_to_edit(&key, "Old"), "Typed");
            d.receive(Update::Answered(key.clone(), rename, Ok(())), cx);
            assert_eq!(d.title_to_edit(&key, "Old"), "Old");
        })
    });
}

#[gpui::test]
fn a_queued_message_is_deleted_by_name_and_not_by_place(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(1800.)));
    cx.update(|w, cx| {
        app.update(cx, |d, cx| {
            let queue = &mut d.threads.entry(key.clone()).or_default().chat.queue;
            for text in ["first", "second", "third"] {
                let item = crate::conversation::Pending::new(text.into(), vec![], true);
                queue.items.push(item);
            }
            queue.next().unwrap();
            cx.notify()
        });
    });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    let composer = cx.debug_bounds("task-composer").unwrap();
    cx.simulate_event(gpui::ScrollWheelEvent {
        position: gpui::point(composer.center().x, composer.top() - gpui::px(100.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-5000.))),
        ..Default::default()
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let button = cx.debug_bounds("Delete").unwrap().center();
    // Not behind the reply box.
    assert!(button.y < cx.debug_bounds("task-composer").unwrap().top());
    // The first arrives between the frame on screen and the click on the last.
    let left = |d: &Desktop| {
        let items = &d.threads[&key].chat.queue.items;
        items.iter().map(|p| p.text.clone()).collect::<Vec<_>>()
    };
    cx.update(|_, cx| {
        app.update(cx, |d, _| {
            d.connection.record_commands();
            d.demo = false;
            let queue = &mut d.threads.get_mut(&key).unwrap().chat.queue;
            queue.finish(true);
            queue.working = true;
        })
    });
    cx.update(|w, cx| {
        use gpui::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
        let down = MouseDownEvent {
            position: button,
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        };
        let up = MouseUpEvent {
            position: button,
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        };
        w.dispatch_event(PlatformInput::MouseDown(down), cx);
        w.dispatch_event(PlatformInput::MouseUp(up), cx);
        assert_eq!(left(app.read(cx)), ["second"]);
    });
}

#[gpui::test]
fn a_chat_beside_a_board_is_read_again_after_maintenance(cx: &mut gpui::TestAppContext) {
    for path in ["/workspaces/w0/board/chat/t0", "/tasks/active/w0/t0"] {
        let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
        cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                let rx = d.connection.record_commands();
                d.demo = false;
                d.connection.signed = true;
                d.receive(Update::Maintenance(None), cx);
                let opened = std::iter::from_fn(|| rx.try_recv().ok()).find_map(|c| match c {
                    Command::Open(key) => Some(key),
                    _ => None,
                });
                assert_eq!(opened.unwrap(), Key::from_path(path), "{path}");
            })
        });
    }
}

#[cfg(test)]
#[path = "day_of_use.rs"]
mod day_of_use;
#[cfg(test)]
#[path = "sweep.rs"]
mod sweep;

#[gpui::test]
fn local_titles_outlive_pages_but_not_a_profile_change_or_logout(cx: &mut gpui::TestAppContext) {
    for cmd in [
        Command::Logout,
        Command::Activate("other".into()),
        Command::AccountGone,
    ] {
        let app = cx.new(|_| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
        app.update(cx, |t, cx| {
            let (inbox, _rx) = async_channel::unbounded();
            t.receive(Update::TitleInbox(inbox.clone()), cx);
            t.route_changed();
            assert!(!inbox.is_closed());
            t.leave(cmd);
            assert!(inbox.is_closed());
        });
    }
}

#[gpui::test]
fn preview_opens_before_the_answer_and_ignores_repeat_clicks_and_late_answers(
    cx: &mut gpui::TestAppContext,
) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let file = Attachment {
        id: "photo".into(),
        filename: "photo.png".into(),
        mime: "image/png".into(),
        ..Default::default()
    };
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.simulate_resize(gpui::size(px(1050.), px(720.)));
    let commands = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let rx = app.update(cx, |d, cx| {
            d.demo = false;
            d.connection.signed = true;
            let rx = d.connection.record_commands();
            d.file(key.clone(), file.clone(), cx);
            d.file(key.clone(), file.clone(), cx);
            rx
        });
        w.draw(cx).clear(cx);
        rx
    });
    let request = || {
        let mut files =
            std::iter::from_fn(|| commands.try_recv().ok()).filter_map(|cmd| match cmd {
                Command::File(k, n, f) => {
                    assert_eq!(k, key);
                    assert_eq!(f.id, file.id);
                    Some(n)
                }
                _ => None,
            });
        let n = files.next().unwrap();
        assert!(files.next().is_none());
        n
    };
    let first = request();
    assert!(cx.debug_bounds("preview-loading").is_some());
    assert!(cx.debug_bounds("Download").is_none());
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        app.update(cx, |d, cx| {
            assert!(d.preview.is_none());
            d.stream_update(
                Update::Preview(
                    key.clone(),
                    first,
                    Ok(crate::attachment::open(
                        file.filename.clone(),
                        &file.mime,
                        vec![],
                    )),
                ),
                cx,
            );
            assert!(d.pending_file.is_none());
            d.file(key.clone(), file.clone(), cx);
            let second = request();
            d.stream_update(Update::Preview(key.clone(), first, Err("late")), cx);
            assert!(matches!(
                d.preview,
                Some(FilePreview::Fetch { error: None, .. })
            ));
            d.stream_update(
                Update::Preview(key.clone(), second, Err("Could not load this file")),
                cx,
            );
        });
        w.draw(cx).clear(cx);
    });
    let retry_button = cx.debug_bounds("Try again").unwrap().center();
    cx.simulate_click(retry_button, Default::default());
    let retry = request();
    cx.update(|w, cx| {
        app.update(cx, |d, cx| {
            assert!(matches!(
                d.preview,
                Some(FilePreview::Fetch { error: None, .. })
            ));
            d.stream_update(
                Update::Preview(
                    key.clone(),
                    retry,
                    Ok(crate::attachment::open(
                        file.filename.clone(),
                        &file.mime,
                        vec![],
                    )),
                ),
                cx,
            );
            assert!(d.preview.is_none());
            assert_eq!(d.pending_file.as_ref().unwrap().name, file.filename);
        });
        w.draw(cx).clear(cx);
    });
}

#[gpui::test]
fn moved_task_sends_offscreen_once_after_the_turn_even_after_restart(
    cx: &mut gpui::TestAppContext,
) {
    use crate::{conversation::Pending, drafts::Drafts};
    use client::{live::DetailRead, local::Local};
    for (restart, late_workspace, echoed) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let root = std::env::temp_dir().join(format!("waiting-{}", getrandom::u64().unwrap()));
        let open = || {
            Drafts::start(
                Local::open(&root, "default", "https://test.invalid", "user", "").unwrap(),
                async_channel::unbounded().0,
            )
        };
        let app = cx.new(|_| Desktop::new("/tasks/active/w3/t3".into(), true, false));
        app.update(cx, |d, cx| {
            d.connection.signed = true;
            d.connection.drafts = open();
            let rx = d.connection.record_commands();
            let old = d.task_shown().unwrap();
            let mut key = old.clone();
            key.space = "w1".into();
            let file = Upload::Stored {
                name: "a.txt".into(),
                mime: "text/plain".into(),
                data: "SGk=".into(),
            };
            let pending = Pending::new("waiting".into(), vec![file], false);
            let id = pending.key.clone();
            let queue = &mut d.threads.entry(old.clone()).or_default().chat.queue;
            queue.working = true;
            queue.items.push(pending);
            let mut held = Pending::new("held".into(), vec![], false);
            held.held = true;
            queue.items.push(held);
            d.keep_queue(&old);
            d.visit("/tasks/active".into());
            assert!(d.connection.watching.contains(&old));
            d.stream_update(Update::TaskMoved(old, key.space.clone(), false), cx);
            assert!(d.connection.watching.contains(&key));
            if restart {
                d.connection.drafts = Drafts::default();
                d.threads.clear();
                d.connection.watching.clear();
                d.connection.drafts = open();
                d.restore_queues();
                d.route_changed();
                assert!(d.connection.watching.contains(&key));
            }
            let board = || {
                let mut b = Board::demo();
                b.tasks[3].key = key.clone();
                b.spaces[1].supports_stop = true;
                b
            };
            if !late_workspace {
                d.receive(Update::Board(board()), cx);
            }
            let mut history = vec![Message::default(), Message {
                metadata: serde_json::json!({
                    "type": "agent_usage", "turnStartedAt": "2027-01-01T00:00:00Z"
                }),
                ..Default::default()
            }];
            if echoed {
                history.push(Message { client_key: id.clone(), ..Default::default() });
            }
            d.stream_update(Update::Feed(key.clone(), 0, history, Default::default()), cx);
            d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
            if late_workspace {
                d.receive(Update::Board(board()), cx);
            }
            let sent = || {
                std::iter::from_fn(|| rx.try_recv().ok()).find_map(|cmd| match cmd {
                    Command::Queued(k, text, files, client_key) => Some((k, text, files, client_key)),
                    Command::Open(Some(_)) => panic!("the list should stay open"),
                    _ => None,
                })
            };
            assert!(sent().is_none(), "agent still busy");
            let ended = Message {
                metadata: serde_json::json!({
                    "type": "agent_usage", "reportedAt": "2027-01-01T00:01:00Z"
                }),
                ..Default::default()
            };
            d.stream_update(Update::Feed(key.clone(), 1, vec![ended], Default::default()), cx);
            assert_eq!(d.threads[&key].chat.queue.sending, !echoed);
            d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
            d.receive(Update::Reconnected, cx);
            if !echoed {
                let (to, text, files, client_key) = sent().unwrap();
                assert_eq!(to, key);
                assert_eq!(text, "waiting");
                assert_eq!(client_key, id);
                assert!(matches!(
                    &files[..],
                    [Upload::Stored { name, data, .. }] if name == "a.txt" && data.as_ref() == "SGk="
                ));
                d.receive(Update::QueueResult(key.clone(), None), cx);
            }
            assert!(sent().is_none());
            assert_eq!(d.path, "/tasks/active");
            assert!(d.connection.watching.is_empty());
            assert_eq!(d.threads[&key].chat.queue.items.len(), 1);
            assert!(d.threads[&key].chat.queue.items[0].held);
            d.connection.drafts = Drafts::default();
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[gpui::test]
fn waiting_reply_survives_team_only_access_and_sends_once_when_writable(
    cx: &mut gpui::TestAppContext,
) {
    use crate::conversation::Pending;
    use client::live::DetailRead;
    let app = cx.new(|_| Desktop::new("/tasks/active".into(), true, false));
    app.update(cx, |d, cx| {
        d.connection.signed = true;
        let rx = d.connection.record_commands();
        let key = d.board.tasks[0].key.clone();
        let personal = std::mem::take(&mut d.board);
        d.visit(key.path("/teams/blue/tasks/active"));
        assert_eq!(d.task_shown(), Some(key.clone()));
        d.receive(Update::Team("blue".into(), personal.tasks.clone()), cx);
        // Team-only pages have no composer. Simulate a previously saved reply.
        let pending = Pending::new("keep this".into(), vec![], false);
        let id = pending.key.clone();
        let queue = &mut d.threads.entry(key.clone()).or_default().chat.queue;
        queue.items.push(pending);
        queue.relocating = true;
        let history = || {
            vec![Message {
                text: "shared conversation".into(),
                ..Default::default()
            }]
        };
        d.stream_update(
            Update::Feed(key.clone(), 0, history(), Default::default()),
            cx,
        );
        d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
        d.visit("/teams/blue/pano".into());
        assert!(d.connection.watching.contains(&key));
        d.receive(Update::Reconnected, cx);
        let queued = || {
            std::iter::from_fn(|| rx.try_recv().ok()).find_map(|cmd| match cmd {
                Command::Queued(k, text, _, client_key) => Some((k, text, client_key)),
                _ => None,
            })
        };
        assert!(queued().is_none());
        let thread = &d.threads[&key];
        assert_eq!(thread.load, Some(DetailRead::Loaded));
        assert_eq!(thread.messages[0].text, "shared conversation");
        assert_eq!(thread.chat.queue.items[0].text, "keep this");
        d.receive(Update::Board(personal), cx);
        assert!(queued().is_none(), "wait for personal history");
        d.stream_update(
            Update::Feed(key.clone(), 0, history(), Default::default()),
            cx,
        );
        d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
        d.receive(Update::Reconnected, cx);
        assert_eq!(queued(), Some((key, "keep this".into(), id)));
        assert!(queued().is_none());
    });
}

#[gpui::test]
fn direct_open_recovers_saved_task_after_upgrade(cx: &mut gpui::TestAppContext) {
    use crate::drafts::Drafts;
    use client::{live::DetailRead, local::Local};
    use serde_json::json;

    for (existing, typed, expected) in [
        ("", "", "old draft"),
        ("", "writing", "writing\n\nold draft"),
        ("saved", "", "saved\n\nold draft"),
    ] {
        let root = std::env::temp_dir().join(format!("direct-{}", getrandom::u64().unwrap()));
        let local = || Local::open(&root, "default", "https://test.invalid", "user", "").unwrap();
        let mut state = local();
        // The 1.5.0 file after a move, including a reply whose POST succeeded.
        let drafts = &mut state.settings.drafts;
        drafts.insert("agent-launches".into(), "{}".into());
        drafts.insert("home:t3".into(), "old draft".into());
        drafts.insert("cards:home:t3".into(), json!(["pin", ["fold"]]).to_string());
        let mut replies = vec![
            json!({"key":"later","text":"held","held":true,"refused":true,
            "atts":[{"filename":"note.txt","mimeType":"text/plain","data":"SGk="}]}),
        ];
        if existing.is_empty() {
            replies.insert(
                0,
                json!({"key":"accepted","text":"posted","atts":[],"held":false,"refused":false}),
            );
        } else {
            // A held-only queue stays on disk until the thread opens.
            drafts.insert("w3:t3".into(), existing.into());
        }
        state.settings.queues.insert("home:t3".into(), replies);
        state.save().unwrap();
        let (app, win) =
            cx.add_window_view(|_, _| Desktop::new("/tasks/active/w3/t3".into(), true, false));
        app.update(win, |d, cx| {
            d.connection.drafts = Drafts::start(local(), async_channel::unbounded().0);
            d.restore_queues();
            let key = d.task_shown().unwrap();
            let copy = Key {
                id: "copy".into(),
                ..key.clone()
            };
            d.visit(copy.path("/tasks/active"));
            d.stream_update(Update::RecoverDrafts(copy), cx);
            d.visit(key.path("/teams/blue/tasks/active"));
            d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
            d.stream_update(Update::RecoverDrafts(key.clone()), cx);
            assert!(d.connection.moved.is_empty());
            d.visit(key.path("/tasks/active"));
        });
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let d = app.read(cx);
            let field = d.threads[&d.task_shown().unwrap()].editor.as_ref().unwrap();
            w.focus(&field.focus_handle(cx), cx);
        });
        if !typed.is_empty() {
            win.simulate_input(typed);
        }
        app.update(win, |d, cx| {
            let key = d.task_shown().unwrap();
            let rx = d.connection.record_commands();
            let echo = Message {
                client_key: "accepted".into(),
                ..Default::default()
            };
            d.stream_update(
                Update::Feed(key.clone(), 0, vec![echo], Default::default()),
                cx,
            );
            for _ in 0..2 {
                d.stream_update(Update::RecoverDrafts(key.clone()), cx);
                d.stream_update(Update::TaskRead(key.clone(), Some(DetailRead::Loaded)), cx);
            }
            let t = &d.threads[&key];
            assert_eq!(t.editor.as_ref().unwrap().read(cx).value(), expected);
            assert_eq!(t.chat.pinned.as_deref(), Some("pin"));
            assert!(t.chat.collapsed.contains("fold"));
            assert_eq!(t.chat.queue.items.len(), 1);
            assert!(t.chat.queue.items[0].held);
            assert!(rx.is_empty(), "neither reply should be sent");
            d.connection.drafts = Default::default();
        });
        let saved = local().settings;
        assert_eq!(saved.drafts["w3:t3"], expected);
        assert!(!saved.drafts.contains_key("home:t3"));
        assert!(!saved.queues.contains_key("home:t3"));
        assert_eq!(saved.queues["w3:t3"][0]["atts"][0]["data"], "SGk=");
        std::fs::remove_dir_all(root).unwrap();
    }
}
