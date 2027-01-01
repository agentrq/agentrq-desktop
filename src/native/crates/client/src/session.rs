// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Keep one Profiles on the data worker. Cloning a Session shares only that
//! profile's transport. Changing servers also changes its cookie namespace.
use crate::{
    api::{Api, Error, Result},
    cookie_jar::ProfileJar,
    identity,
    routes::*,
    server_config::*,
    vault,
};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, io, path::PathBuf, sync::Arc, time::Duration};
struct Config(PathBuf);
impl ConfigFile for Config {
    fn read_file(&self) -> io::Result<String> {
        fs::read_to_string(&self.0)
    }
    fn write_file(&self, s: &str) -> io::Result<()> {
        vault::write_private(&self.0, s.as_bytes())
    }
}
/// Profile configuration and per-server sessions owned by the data worker.
pub struct Profiles {
    root: PathBuf,
    locked: Option<String>,
    sessions: HashMap<PathBuf, Session>,
}
impl Profiles {
    /// Use a native-only directory. An invalid managed URL fails closed.
    pub fn open(root: PathBuf) -> Result<Self> {
        Self::with_lock(root, std::env::var("AGENTRQ_SERVER_URL").ok().as_deref())
    }
    pub(crate) fn with_lock(root: PathBuf, managed: Option<&str>) -> Result<Self> {
        let locked = managed
            .filter(|s| !s.trim().is_empty())
            .map(|s| normalize_server_url(s).map_err(Error::Invalid))
            .transpose()?;
        Ok(Self {
            root,
            locked,
            sessions: HashMap::new(),
        })
    }
    /// The folder everything of these profiles is kept in.
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }
    // The core store owns a non-Send id factory. Keep it local to each
    // operation so Profiles may move between worker tasks.
    fn config(&self) -> ServerConfigStore<Config> {
        ServerConfigStore::new(Config(self.root.join(CONFIG_FILENAME)))
    }
    /// Return the managed server override, if configured.
    pub fn locked_server(&self) -> Option<&str> {
        self.locked.as_deref()
    }
    /// Load the saved profiles, falling back to the default configuration.
    pub fn list(&self) -> ServerConfig {
        self.config().load()
    }
    /// Create a profile without a selected server.
    pub fn add(&mut self, label: &str) -> Result<ServerConfig> {
        Ok(self.config().add_profile(label)?)
    }
    /// Select an existing profile. Unknown IDs leave the selection unchanged.
    pub fn activate(&mut self, id: &str) -> Result<ServerConfig> {
        Ok(self.config().activate_profile(id)?)
    }
    /// Drop a profile after closing its workers. The final profile stays.
    pub fn remove(&mut self, id: &str, fallback: &str) -> Result<ServerConfig> {
        let old = self.list();
        if !crate::profiles::is_valid_profile_id(id) || !old.profiles.iter().any(|p| p.id == id) {
            return Ok(old);
        }
        let next = self.config().remove_profile(id, fallback)?;
        if !next.profiles.iter().any(|p| p.id == id) {
            self.sessions.retain(|_, session| {
                if session.id == id {
                    session.cancel_pending();
                    session.jar.retire();
                    false
                } else {
                    true
                }
            });
            use agentrq_desktop_core::side_panel::{
                child::panel_data_dir, permission_store::PermissionStore,
            };
            PermissionStore::new(&self.root, id).forget();
            let [drafts, pages] = crate::local::profile_dirs(&self.root, id);
            // The profile is already gone from the list, so this is not asked
            // for again: one that cannot be deleted must not keep the others.
            let mut failed = None;
            for dir in [
                self.root.join("sessions").join(id),
                self.root.join("guests").join(panel_data_dir(id)),
                drafts,
                pages,
            ] {
                if let Err(e) = fs::remove_dir_all(dir)
                    && e.kind() != io::ErrorKind::NotFound
                {
                    failed.get_or_insert(e);
                }
            }
            if let Some(e) = failed {
                return Err(e.into());
            }
        }
        Ok(next)
    }
    /// Save a nonblank profile label.
    pub fn rename(&mut self, id: &str, label: &str) -> Result<ServerConfig> {
        Ok(self.config().rename_profile(id, label)?)
    }
    /// Verify the server before saving it for the active profile.
    ///
    /// # Errors
    /// Fails for managed connections, rejected servers or an unsuccessful save.
    pub async fn choose(&mut self, input: &str) -> Result<GetAuthConfigReply> {
        if self.locked.is_some() {
            return Err(Error::Invalid(CONNECTION_LOCKED_REASON));
        }
        let api = Api::new(input)?;
        let config = probe(&api).await?;
        self.config().save(api.server()).map_err(|e| match e {
            SaveError::Invalid(s) => Error::Invalid(s),
            SaveError::Io(e) => Error::Io(e),
        })?;
        Ok(config)
    }
    /// Open or reuse the active profile’s session.
    pub fn active(&mut self) -> Result<Session> {
        self.session_for(&self.config().active())
    }

    /// Read another profile's identity without making it active.
    pub fn other_sessions(&mut self) -> Vec<Session> {
        let list = self.list();
        list.profiles
            .iter()
            .filter(|p| p.id != list.active_profile_id)
            .filter_map(|p| self.session_for(p).ok())
            .collect()
    }

    /// Only the profile worker writes, after checking the lookup is still current.
    pub fn remember(&self, id: &str, account: &identity::Account) -> Result<()> {
        self.config()
            .remember_account(id, &serde_json::to_value(account)?)?;
        Ok(())
    }

    fn session_for(&mut self, p: &crate::profiles::Profile) -> Result<Session> {
        let url = self.locked.as_deref().unwrap_or(&p.server_url);
        let base = normalize_server_url(url).map_err(Error::Invalid)?;
        let dir = self.root.join("sessions").join(&p.id).join(digest(&base));
        if let Some(s) = self.sessions.get(&dir) {
            return Ok(s.clone());
        }
        // A missing vault leaves the old cookie file untouched. Expose the
        // fallback to the shell through Session::memory_only.
        let vault = vault::load_key(&dir.join("key"))
            .ok()
            .map(|k| vault::Vault::new(&k));
        let memory_only = vault.is_none();
        let jar = Arc::new(ProfileJar::open(dir.join("cookies"), vault));
        let api = Api::build(
            &base,
            reqwest::Client::builder().cookie_provider(jar.clone()),
        )?;
        let session = Session {
            id: p.id.clone(),
            api,
            jar,
            memory_only,
            pending: Default::default(),
        };
        self.sessions.insert(dir, session.clone());
        Ok(session)
    }
    /// Read the active user and remember their identity for the profile switcher.
    pub async fn identify(&mut self) -> Result<AuthenticatedUser> {
        let session = self.active()?;
        let user = tokio::time::timeout(
            Duration::from_millis(identity::IDENTITY_TIMEOUT_MS),
            get_auth_user().send(&session.api),
        )
        .await
        .map_err(|_| Error::Timeout)??;
        // Only for the switcher's label: a full disk is no reason to sign out.
        if let Err(e) = self
            .config()
            .remember_account(&session.id, &serde_json::to_value(&user)?)
        {
            eprintln!("Could not save the account's name: {e}");
        }
        Ok(user)
    }
}
/// Check for the expected sign-in configuration without saving the server.
pub async fn probe(api: &Api) -> Result<GetAuthConfigReply> {
    let config = get_auth_config().send(api).await?;
    if config.root_login_enabled.is_none() && config.github_login_enabled.is_none() {
        return Err(Error::Invalid(REASON_NOT_AGENTRQ));
    }
    Ok(config)
}
/// A profile and its shared transport, cookie jar and pending sign-in.
#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub api: Api,
    pub(crate) jar: Arc<ProfileJar>,
    memory_only: bool,
    pub(crate) pending: Arc<std::sync::Mutex<Option<crate::sign_in::Cancel>>>,
}
impl Session {
    /// A display read must not rotate the active session or accept Set-Cookie.
    /// Other sessions can renew their own expired access cookie as usual.
    pub async fn display_account(&self, active: bool) -> Result<Option<identity::Account>> {
        use reqwest::cookie::CookieStore;
        let lookup = async {
            let user = if active {
                let server = self.api.server();
                let url = url::Url::parse(&format!("{server}{}", identity::USER_PATH))
                    .map_err(|_| Error::Invalid("bad server"))?;
                let mut headers = http::HeaderMap::new();
                if let Some(cookie) = self.jar.cookies(&url) {
                    headers.insert(http::header::COOKIE, cookie);
                }
                let api = Api::build(server, reqwest::Client::builder().default_headers(headers))?;
                get_auth_user().without_refresh().send(&api).await?
            } else {
                get_auth_user().send(&self.api).await?
            };
            Ok(identity::describe_identity(&serde_json::to_value(user)?))
        };
        tokio::time::timeout(Duration::from_millis(identity::IDENTITY_TIMEOUT_MS), lookup)
            .await
            .map_err(|_| Error::Timeout)?
    }

    fn cancel_pending(&self) {
        if let Some(attempt) = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            attempt.cancel();
        }
    }
    /// Whether the session started without a usable on-disk key.
    pub fn memory_only(&self) -> bool {
        self.memory_only
    }
    /// The pinned server's password field is a root access token.
    pub async fn password(&self, password: &str) -> Result<AuthenticatedUser> {
        self.cancel_pending();
        post_auth_root_login(&PostAuthRootLoginBody {
            root_token: Some(password.trim().into()),
            ..Default::default()
        })
        .send(&self.api)
        .await?;
        get_auth_user().send(&self.api).await
    }
    /// Renew the session unless another request already renewed this generation.
    pub async fn refresh(&self) -> Result<()> {
        self.api.renew(self.api.generation().await).await
    }
    /// End the session at the server, then forget its credentials here. One
    /// that could not be ended stays, as on the web: still signed in, the
    /// person loses nothing. With the account `gone` there is none to keep.
    pub async fn sign_out(&self, gone: bool) -> Result<()> {
        self.cancel_pending();
        let logout = post_auth_logout().timeout(Duration::from_secs(10));
        self.api
            .end_session(logout, gone, || self.jar.clear())
            .await
    }
}

pub(crate) fn digest(key: &str) -> String {
    use std::fmt::Write;
    let digest = Sha256::digest(key.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(hex, "{byte:02x}").expect("writing to a String is infallible");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, reply};
    #[tokio::test]
    async fn menu_reads_cannot_change_the_active_session() {
        let server = TestServer::start(|r| match r.target.as_str() {
            "/api/v1/auth/config" => reply("200 OK", &[], r#"{"rootLoginEnabled":true}"#),
            _ => reply("401 Unauthorized", &["Set-Cookie: at=replaced; Path=/"], ""),
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::with_lock(dir.path().to_owned(), None).unwrap();
        profiles.choose(&server.url).await.unwrap();
        let active = profiles.active().unwrap();
        let url = server.url.parse().unwrap();
        active
            .jar
            .adopt(&cookie_store::RawCookie::new("at", "mine"), &url);
        assert!(matches!(
            active.display_account(true).await,
            Err(Error::Http(401, _))
        ));
        assert_eq!(server.requests().len(), 2);
        assert_eq!(server.requests()[1].header("cookie"), Some("at=mine"));
        assert_eq!(active.jar.sent_to(&url)[0].value(), "mine");
    }

    /// A request sent before the sign-out is refused while the logout is on
    /// its way: its refresh must not set new cookies after the clear.
    #[tokio::test]
    async fn a_late_refresh_cannot_undo_a_sign_out() {
        use crate::test_server::Step;
        let asked = Arc::new(tokio::sync::Notify::new());
        let signal = asked.clone();
        let slow = |wait, mut answer: Vec<Step>| {
            answer.insert(0, Step::Wait(wait));
            answer
        };
        let server = TestServer::start(move |r| match r.target.as_str() {
            "/api/v1/auth/root/login" => reply(
                "200 OK",
                &["set-cookie: at=old; Path=/; Max-Age=3600"],
                "{}",
            ),
            "/api/v1/auth/refresh" if r.header("cookie").is_some() => slow(
                500,
                reply(
                    "200 OK",
                    &["set-cookie: at=new; Path=/; Max-Age=3600"],
                    "{}",
                ),
            ),
            "/api/v1/auth/logout" => slow(300, reply("204 No Content", &[], "")),
            "/api/v1/auth/user" => {
                signal.notify_one();
                slow(100, reply("401 Unauthorized", &[], ""))
            }
            _ => reply("401 Unauthorized", &[], ""),
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let session = || {
            Profiles::with_lock(dir.path().into(), Some(&server.url))
                .unwrap()
                .active()
                .unwrap()
        };
        let profile = session();
        post_auth_root_login(&Default::default())
            .send(&profile.api)
            .await
            .unwrap();
        let api = profile.api.clone();
        let request = tokio::spawn(async move { get_auth_user().send(&api).await });
        asked.notified().await;
        profile.sign_out(false).await.unwrap();
        assert!(request.await.unwrap().is_err());
        let url = url::Url::parse(&server.url).unwrap();
        assert!(profile.jar.sent_to(&url).is_empty());
        assert!(session().jar.sent_to(&url).is_empty());
    }

    #[tokio::test]
    async fn a_sign_out_the_server_did_not_confirm_keeps_the_session() {
        for (status, gone, kept) in [
            ("502 Bad Gateway", false, true),
            ("502 Bad Gateway", true, false),
            ("401 Unauthorized", false, false),
            ("204 No Content", false, false),
        ] {
            let server = TestServer::start(move |r| match r.target.as_str() {
                "/api/v1/auth/logout" => reply(status, &[], ""),
                _ => reply(
                    "200 OK",
                    &["set-cookie: at=mine; Path=/; Max-Age=3600"],
                    "{}",
                ),
            })
            .await;
            let dir = tempfile::tempdir().unwrap();
            let profile = Profiles::with_lock(dir.path().into(), Some(&server.url))
                .unwrap()
                .active()
                .unwrap();
            profile.password("secret").await.unwrap();
            assert_eq!(profile.sign_out(gone).await.is_err(), kept, "{status}");
            let url = url::Url::parse(&server.url).unwrap();
            assert_eq!(!profile.jar.sent_to(&url).is_empty(), kept, "{status}");
        }
    }

    /// The old session's refresh is on its way when somebody else signs in.
    #[tokio::test]
    async fn a_late_refresh_cannot_undo_a_sign_in() {
        use crate::test_server::Step;
        for provider in [false, true] {
            let refreshing = Arc::new(tokio::sync::Notify::new());
            let signal = refreshing.clone();
            let server = TestServer::start(move |r| match r.target.as_str() {
                "/api/v1/auth/root/login" => reply(
                    "200 OK",
                    &["set-cookie: at=second; Path=/; Max-Age=3600"],
                    "{}",
                ),
                "/api/v1/auth/refresh" => {
                    signal.notify_one();
                    let mut answer = reply(
                        "200 OK",
                        &["set-cookie: at=first; Path=/; Max-Age=3600"],
                        "{}",
                    );
                    answer.insert(0, Step::Wait(300));
                    answer
                }
                "/api/v1/auth/user" if r.header("cookie") == Some("at=second") => {
                    reply("200 OK", &[], r#"{"id":"second"}"#)
                }
                _ => reply("401 Unauthorized", &[], ""),
            })
            .await;
            let dir = tempfile::tempdir().unwrap();
            let profile = Profiles::with_lock(dir.path().into(), Some(&server.url))
                .unwrap()
                .active()
                .unwrap();
            let old = profile.clone();
            let refresh = tokio::spawn(async move { old.refresh().await });
            refreshing.notified().await;
            let user = if provider {
                let cookie = crate::sign_in::Cookie::parse(
                    "at=second; Path=/; Domain=127.0.0.1; Max-Age=300",
                )
                .unwrap();
                let attempt = profile.start_sign_in().unwrap();
                attempt.finish(vec![cookie]).await.unwrap()
            } else {
                profile.password("secret").await.unwrap()
            };
            assert_eq!(user.id.as_deref(), Some("second"));
            let _ = refresh.await.unwrap();
            let url = url::Url::parse(&server.url).unwrap();
            let sent = profile.jar.sent_to(&url);
            let values: Vec<_> = sent.iter().map(|c| c.value()).collect();
            assert_eq!(values, ["second"], "provider {provider}");
        }
    }

    #[test]
    fn one_directory_in_use_does_not_keep_the_other_private_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::open(dir.path().into()).unwrap();
        let id = profiles.list().active_profile_id;
        profiles.add("Second").unwrap();
        let [drafts, pages] = crate::local::profile_dirs(dir.path(), &id);
        // A file where the directory should be cannot be removed as one.
        let sessions = dir.path().join("sessions").join(&id);
        let _ = fs::remove_dir_all(&sessions);
        fs::create_dir_all(sessions.parent().unwrap()).unwrap();
        fs::write(&sessions, "").unwrap();
        for private in [&drafts, &pages] {
            fs::create_dir_all(private).unwrap();
        }
        assert!(profiles.remove(&id, "").is_err());
        assert!(!drafts.exists() && !pages.exists());
    }

    #[tokio::test]
    async fn activation_reads_enabled_and_linked_addons_from_each_server() {
        let dir = tempfile::tempdir().unwrap();
        let mut profiles = Profiles::with_lock(dir.path().into(), None).unwrap();
        let mut servers = Vec::new();
        for addons in [r#"["teams","projects"]"#, "[]"] {
            let server = TestServer::start(move |r| match r.target.as_str() {
                "/api/v1/auth/config" => reply("200 OK", &[], r#"{"rootLoginEnabled":true}"#),
                "/api/v1/auth/user" => reply(
                    "200 OK",
                    &[],
                    &format!(
                        r#"{{"id":"a","addons":{addons},"linkedAddons":["teams","projects"]}}"#
                    ),
                ),
                _ => reply("404 Not Found", &[], ""),
            })
            .await;
            if !servers.is_empty() {
                profiles.add("Second").unwrap();
            }
            profiles.choose(&server.url).await.unwrap();
            servers.push((profiles.active().unwrap().id, server));
        }
        for i in [0, 1, 0] {
            profiles.activate(&servers[i].0).unwrap();
            let user = profiles.identify().await.unwrap();
            assert_eq!(user.linked_addons.unwrap(), ["teams", "projects"]);
            assert_eq!(user.addons.unwrap().len(), if i == 0 { 2 } else { 0 });
        }
    }

    #[tokio::test]
    async fn isolated_persistent_and_locked() {
        let dir = tempfile::tempdir().unwrap();
        let server = TestServer::start(|r| match r.target.as_str() {
            "/api/v1/auth/config" => reply("200 OK", &[], r#"{"rootLoginEnabled":true}"#),
            "/api/v1/auth/root/login" => reply(
                "200 OK",
                &["set-cookie: at=secret; Path=/; Max-Age=3600"],
                "{}",
            ),
            "/api/v1/auth/logout" => reply("204 No Content", &[], ""),
            _ if r.header("cookie") == Some("at=secret") => {
                reply("200 OK", &[], r#"{"name":"Alice","id":"a"}"#)
            }
            _ => reply("401 Unauthorized", &[], ""),
        })
        .await;
        let root = dir.path().to_owned();
        let mut p = Profiles::with_lock(root.clone(), None).unwrap();
        p.choose(&server.url).await.unwrap();
        let first = p.active().unwrap();
        first.password("xyz").await.unwrap();
        assert!(!first.memory_only());
        assert_eq!(p.identify().await.unwrap().id.unwrap(), "a");
        let other = p.add("Second").unwrap().active_profile_id;
        p.rename(&other, "Another").unwrap();
        p.choose(&server.url).await.unwrap();
        assert!(matches!(p.identify().await, Err(Error::Expired)));
        let second = p.active().unwrap();
        second.password("xyz").await.unwrap();
        let guest = root.join("guests").join(format!("panel-{other}"));
        fs::create_dir_all(&guest).unwrap();
        fs::write(guest.join("cookies"), "secret").unwrap();
        // Drafts and the task pages' cache, of each profile.
        let stores = |profile: &str| {
            [root.clone(), root.join(crate::local::PAGES)].map(|at| {
                let local = crate::local::Local::open(&at, profile, &server.url, "a", "").unwrap();
                local.save().unwrap();
                at.join("local").join(profile)
            })
        };
        let (kept, gone) = (stores(&first.id), stores(&other));
        p.activate(&first.id).unwrap();
        assert_eq!(p.other_sessions()[0].id, other);
        assert_eq!(p.list().active_profile_id, first.id);
        assert_eq!(p.remove(&other, &first.id).unwrap().profiles.len(), 1);
        assert!(!guest.exists());
        assert!(gone.iter().all(|dir| !dir.exists()));
        assert!(kept.iter().all(|dir| dir.exists()));
        assert!(p.other_sessions().is_empty());
        let url = server.url.parse().unwrap();
        assert!(second.jar.sent_to(&url).is_empty());
        // A late response or guest sign-in cannot recreate the deleted jar.
        assert!(matches!(second.password("xyz").await, Err(Error::Expired)));
        assert!(
            !second
                .jar
                .adopt(&cookie_store::RawCookie::new("at", "late"), &url)
        );
        second.jar.clear();
        assert!(second.jar.sent_to(&url).is_empty());
        assert_eq!(p.remove(&first.id, "").unwrap().profiles.len(), 1);
        assert!(!root.join("sessions").join(&other).exists());
        let mut p = Profiles::with_lock(root, Some(&server.url)).unwrap();
        assert!(p.choose("other").await.is_err());
        assert_eq!(p.identify().await.unwrap().name.unwrap(), "Alice");
        p.active().unwrap().sign_out(false).await.unwrap();
        assert!(matches!(p.identify().await, Err(Error::Expired)));
    }
}
