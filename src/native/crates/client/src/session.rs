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
    // The core store owns a non-Send id factory. Keep it local to each
    // operation so Profiles may move between worker tasks.
    fn config(&self) -> ServerConfigStore<Config> {
        ServerConfigStore::new(Config(self.root.join(CONFIG_FILENAME)))
    }
    pub fn locked_server(&self) -> Option<&str> {
        self.locked.as_deref()
    }
    pub fn list(&self) -> ServerConfig {
        self.config().load()
    }
    pub fn add(&mut self, label: &str) -> Result<ServerConfig> {
        Ok(self.config().add_profile(label)?)
    }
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
                    session.jar.clear();
                    false
                } else {
                    true
                }
            });
            let dir = self.root.join("sessions").join(id);
            if dir.try_exists()? {
                fs::remove_dir_all(dir)?;
            }
        }
        Ok(next)
    }
    pub fn rename(&mut self, id: &str, label: &str) -> Result<ServerConfig> {
        Ok(self.config().rename_profile(id, label)?)
    }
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
    pub fn active(&mut self) -> Result<Session> {
        let p = self.config().active();
        let url = self.locked.as_deref().unwrap_or(&p.server_url);
        let base = normalize_server_url(url).map_err(Error::Invalid)?;
        let dir = self.root.join("sessions").join(&p.id).join(digest(&base));
        if let Some(s) = self.sessions.get(&dir) {
            return Ok(s.clone());
        }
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
            id: p.id,
            api,
            jar,
            memory_only,
            pending: Default::default(),
        };
        self.sessions.insert(dir, session.clone());
        Ok(session)
    }
    pub async fn identify(&mut self) -> Result<AuthenticatedUser> {
        let session = self.active()?;
        let user = get_auth_user()
            .timeout(Duration::from_millis(identity::IDENTITY_TIMEOUT_MS))
            .send(&session.api)
            .await?;
        self.config()
            .remember_account(&session.id, &serde_json::to_value(&user)?)?;
        Ok(user)
    }
}
pub async fn probe(api: &Api) -> Result<GetAuthConfigReply> {
    let config = get_auth_config().send(api).await?;
    if config.root_login_enabled.is_none() && config.github_login_enabled.is_none() {
        return Err(Error::Invalid(REASON_NOT_AGENTRQ));
    }
    Ok(config)
}
#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub api: Api,
    pub(crate) jar: Arc<ProfileJar>,
    memory_only: bool,
    pub(crate) pending: Arc<std::sync::Mutex<Option<crate::sign_in::Cancel>>>,
}
impl Session {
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
    pub async fn refresh(&self) -> Result<()> {
        self.api.renew(self.api.generation().await).await
    }
    /// Forget local credentials even if revocation cannot reach the server.
    pub async fn sign_out(&self) -> Result<()> {
        self.cancel_pending();
        self.api
            .end_session(post_auth_logout(), || self.jar.clear())
            .await
    }
}

pub(crate) fn digest(key: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(key.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            write!(s, "{b:02x}").unwrap();
            s
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{TestServer, reply};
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
        profile.sign_out().await.unwrap();
        assert!(request.await.unwrap().is_err());
        let url = url::Url::parse(&server.url).unwrap();
        assert!(profile.jar.sent_to(&url).is_empty());
        assert!(session().jar.sent_to(&url).is_empty());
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
        p.activate(&first.id).unwrap();
        assert_eq!(p.remove(&other, &first.id).unwrap().profiles.len(), 1);
        assert_eq!(p.remove(&first.id, "").unwrap().profiles.len(), 1);
        assert!(!root.join("sessions").join(&other).exists());
        let mut p = Profiles::with_lock(root, Some(&server.url)).unwrap();
        assert!(p.choose("other").await.is_err());
        assert_eq!(p.identify().await.unwrap().name.unwrap(), "Alice");
        p.active().unwrap().sign_out().await.unwrap();
        assert!(matches!(p.identify().await, Err(Error::Expired)));
    }
}
