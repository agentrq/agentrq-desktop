// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Give the guest only [Start]. Create a fresh temporary side panel store
//! for each attempt. Once the server sets `at`, read all cookies (including
//! path-scoped `rt`) and destroy the temporary store on every exit.
//! Keep [SignIn] on the profile worker. Dropping it abandons the attempt.
use crate::{
    api::{Api, Error, Result},
    auth,
    cookie_jar::ProfileJar,
    cookie_transfer::take_session,
    routes::{AuthenticatedUser, get_auth_user},
    session::Session,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use url::Url;

pub type Cookie = cookie_store::RawCookie<'static>;
pub const TIME_LIMIT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug)]
pub struct Start {
    pub url: Url,
    pub allowed_host: String,
    /// The access cookie completes a login. Collect refresh and device
    /// cookies too, but neither alone proves a session.
    pub cookie_names: &'static [&'static str],
    pub deadline: Instant,
}
/// The server's own login page, preserving an installation's base path.
pub fn start(server: &str) -> Result<Start> {
    let server = Api::new(server)?;
    let url = Url::parse(&format!("{}/login", server.server()))
        .map_err(|_| Error::Invalid("invalid login URL"))?;
    Ok(Start {
        allowed_host: url.host_str().ok_or(Error::Invalid("missing host"))?.into(),
        url,
        cookie_names: &[auth::AUTH_COOKIE],
        deadline: Instant::now() + TIME_LIMIT,
    })
}

#[derive(Clone)]
pub struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}
pub struct SignIn {
    pub request: Start,
    session: Session,
    deadline: Instant,
    cancel: Cancel,
}
impl Session {
    /// Send a clone of request to the guest. Keep the attempt bound to this
    /// profile even if another profile is activated while the panel is open.
    pub fn start_sign_in(&self) -> Result<SignIn> {
        let request = start(self.api.server())?;
        let cancel = Cancel(Arc::default());
        if let Some(previous) = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(cancel.clone())
        {
            previous.cancel();
        }
        Ok(SignIn {
            deadline: request.deadline,
            request,
            session: self.clone(),
            cancel,
        })
    }
}
impl SignIn {
    pub fn cancellation(&self) -> Cancel {
        self.cancel.clone()
    }
    pub fn cancel(&self) {
        self.cancel.cancel()
    }
    fn remaining(&self) -> Result<Duration> {
        if self.cancel.0.load(Ordering::Acquire) {
            return Err(Error::Invalid("sign-in cancelled"));
        }
        self.deadline
            .min(self.request.deadline)
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or(Error::Timeout)
    }
    /// Verify the guest alone, never a previous profile cookie or a silent
    /// refresh. No credential reaches disk on rejection, timeout or cancellation.
    pub async fn finish(self, cookies: Vec<Cookie>) -> Result<AuthenticatedUser> {
        self.remaining()?;
        let base = self.session.api.server();
        let server = Url::parse(base).map_err(|_| Error::Invalid("bad server"))?;
        let host = server.host_str().ok_or(Error::Invalid("missing host"))?;
        let mut accepted = Vec::new();
        for mut cookie in cookies {
            if !matches!(cookie.name(), auth::AUTH_COOKIE | "rt" | "dev")
                || cookie.value().is_empty()
            {
                continue;
            }
            if !cookie
                .domain()
                .is_some_and(|d| d.eq_ignore_ascii_case(host))
            {
                continue;
            }
            if accepted.iter().any(|c: &Cookie| c.name() == cookie.name()) {
                return Err(Error::Invalid("ambiguous session cookie"));
            }
            // The shared webview transfer preserves absolute expiry.
            if let Some(age) = cookie.max_age() {
                if !age.is_positive() {
                    continue;
                }
                cookie.set_expires(time::OffsetDateTime::now_utc().saturating_add(age));
            }
            accepted.push(cookie);
        }
        let temporary = Arc::new(ProfileJar::open(Default::default(), None));
        if !take_session(accepted.clone(), base, Some(&temporary)).0 {
            return Err(Error::Invalid(auth::REASON_INCOMPLETE));
        }
        let api = Api::build(
            base,
            reqwest::Client::builder().cookie_provider(temporary.clone()),
        )?;
        let user = tokio::time::timeout(
            self.remaining()?.min(Duration::from_secs(10)),
            get_auth_user().without_refresh().send(&api),
        )
        .await
        .map_err(|_| Error::Timeout)??;
        if user.id.as_ref().is_none_or(String::is_empty) {
            return Err(Error::Invalid("missing signed-in user"));
        }
        self.remaining()?;
        let _guard = self
            .session
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if self.cancel.0.swap(true, Ordering::AcqRel) {
            return Err(Error::Invalid("sign-in cancelled"));
        }
        self.session.jar.clear();
        if !take_session(accepted, base, Some(&self.session.jar)).0 {
            return Err(Error::Invalid(auth::REASON_INCOMPLETE));
        }
        Ok(user)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        session::Profiles,
        test_server::{TestServer, reply},
    };
    fn cookies() -> Vec<Cookie> {
        ["at=valid; Path=/", "rt=renew; Path=/api/v1/auth/refresh"]
            .into_iter()
            .map(|c| {
                Cookie::parse(format!("{c}; Domain=127.0.0.1; Max-Age=300; HttpOnly")).unwrap()
            })
            .collect()
    }
    #[tokio::test]
    async fn only_verified_server_cookies_survive() {
        let server = TestServer::start(|r| {
            if r.header("cookie") == Some("at=valid") {
                reply("200 OK", &[], r#"{"id":"u"}"#)
            } else {
                reply("401 Unauthorized", &[], "")
            }
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let session = || {
            Profiles::with_lock(dir.path().into(), Some(&server.url))
                .unwrap()
                .active()
                .unwrap()
        };
        let s = session();
        let attempt = s.start_sign_in().unwrap();
        assert_eq!(attempt.request.url.path(), "/login");
        assert_eq!(attempt.request.cookie_names, &["at"]);
        assert_eq!(attempt.request.allowed_host, "127.0.0.1");
        let mut input = cookies();
        input.push(Cookie::parse("at=wrong; Domain=other.local").unwrap());
        assert_eq!(
            attempt.finish(input).await.unwrap().id.as_deref(),
            Some("u")
        );
        let reopened = session();
        let refresh = Url::parse(&format!("{}/api/v1/auth/refresh", server.url)).unwrap();
        assert!(reopened.jar.has("rt", &refresh));
        let mut bad = cookies();
        bad[0].set_value("rejected");
        assert!(s.start_sign_in().unwrap().finish(bad).await.is_err());
        assert_eq!(server.requests().len(), 2);
        assert!(get_auth_user().send(&session().api).await.is_ok());
    }
    #[tokio::test]
    async fn reject_foreign_expired_cancelled_and_superseded() {
        let dir = tempfile::tempdir().unwrap();
        let s = Profiles::with_lock(dir.path().into(), Some("https://app.example.org/base"))
            .unwrap()
            .active()
            .unwrap();
        let attempt = s.start_sign_in().unwrap();
        assert_eq!(attempt.request.url.path(), "/base/login");
        assert!(attempt.finish(cookies()).await.is_err());
        let mut late = s.start_sign_in().unwrap();
        late.request.deadline = Instant::now();
        assert!(matches!(late.finish(cookies()).await, Err(Error::Timeout)));
        let old = s.start_sign_in().unwrap();
        let active = s.start_sign_in().unwrap();
        assert!(matches!(
            old.finish(vec![]).await,
            Err(Error::Invalid("sign-in cancelled"))
        ));
        active.cancellation().cancel();
        assert!(matches!(
            active.finish(vec![]).await,
            Err(Error::Invalid("sign-in cancelled"))
        ));
    }
}
