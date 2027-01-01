// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Give the guest only [Start](crate::sign_in::Start). Create a fresh temporary side panel store
//! for each attempt. Once the server sets `at`, read all cookies (including
//! path-scoped `rt`) and destroy the temporary store on every exit.
//! Keep [SignIn](crate::sign_in::SignIn) on the profile worker. Dropping it abandons the attempt.
use crate::{
    api::{Api, Error, Result},
    auth,
    cookie_jar::ProfileJar,
    cookie_transfer::take_session,
    routes::{AuthenticatedUser, get_auth_user},
    session::Session,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use url::Url;

/// An owned cookie returned by the temporary guest.
pub type Cookie = cookie_store::RawCookie<'static>;
/// Maximum lifetime of a sign-in attempt.
pub const TIME_LIMIT: Duration = Duration::from_secs(300);

/// Navigation and cookie constraints for the temporary sign-in window.
#[derive(Clone, Debug)]
pub struct Start {
    pub url: Url,
    pub allowed_host: String,
    /// The access cookie completes a login. Collect refresh and device
    /// cookies too, but neither alone proves a session.
    pub cookie_names: &'static [&'static str],
    pub deadline: Instant,
}
/// The session cookies among `cookies` that a browser sends `host`: its own,
/// or a parent domain's, as a hosted server sets them. The most specific of a
/// name wins, and two alike are refused.
pub fn session_cookies(
    cookies: impl IntoIterator<Item = Cookie>,
    host: &str,
) -> Result<Vec<Cookie>> {
    let specificity = |cookie: &Cookie| {
        let domain = cookie.domain().unwrap_or_default().trim_start_matches('.');
        (domain.len(), cookie.path().map_or(0, str::len))
    };
    let mut kept: Vec<Cookie> = Vec::new();
    for cookie in cookies {
        if !matches!(cookie.name(), auth::AUTH_COOKIE | "rt" | "dev")
            || cookie.value().is_empty()
            || !cookie
                .domain()
                .is_some_and(|domain| auth::cookie_domain_matches(domain, host))
        {
            continue;
        }
        let Some(old) = kept.iter_mut().find(|old| old.name() == cookie.name()) else {
            kept.push(cookie);
            continue;
        };
        match specificity(&cookie).cmp(&specificity(old)) {
            std::cmp::Ordering::Greater => *old = cookie,
            std::cmp::Ordering::Less => {}
            std::cmp::Ordering::Equal => return Err(Error::Invalid("ambiguous session cookie")),
        }
    }
    Ok(kept)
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

/// Shared cancellation signal for one sign-in attempt.
#[derive(Clone)]
pub struct Cancel(tokio::sync::watch::Sender<bool>);
impl Cancel {
    /// Stop this attempt, including an in-flight verification.
    pub fn cancel(&self) {
        self.0.send_replace(true);
    }
}
/// One pending verification bound to its original profile.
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
        let cancel = Cancel(tokio::sync::watch::channel(false).0);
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
    /// Get a handle that can interrupt verification when the guest closes.
    pub fn cancellation(&self) -> Cancel {
        self.cancel.clone()
    }
    /// Stop this attempt, including an in-flight verification.
    pub fn cancel(&self) {
        self.cancel.cancel()
    }
    fn remaining(&self) -> Result<Duration> {
        if *self.cancel.0.borrow() {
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
        let live = cookies.into_iter().filter_map(|mut cookie| {
            // The shared webview transfer preserves absolute expiry.
            if let Some(age) = cookie.max_age() {
                if !age.is_positive() {
                    return None;
                }
                cookie.set_expires(time::OffsetDateTime::now_utc().saturating_add(age));
            }
            Some(cookie)
        });
        let accepted = session_cookies(live, host)?;
        let temporary = Arc::new(ProfileJar::open(Default::default(), None));
        let (true, accepted) = take_session(accepted, base, Some(&temporary)) else {
            return Err(Error::Invalid(auth::REASON_INCOMPLETE));
        };
        let api = Api::build(
            base,
            reqwest::Client::builder().cookie_provider(temporary.clone()),
        )?;
        // Panel closure must also release the worker when the server is
        // silent. wait_for observes cancellation even before the first poll.
        let mut cancelled = self.cancel.0.subscribe();
        let verify = get_auth_user().without_refresh().send(&api);
        let limit = self.remaining()?.min(Duration::from_secs(10));
        let user = tokio::select! {
            _ = cancelled.wait_for(|done| *done) => return Err(Error::Invalid("sign-in cancelled")),
            answer = tokio::time::timeout(limit, verify) => answer.map_err(|_| Error::Timeout)??,
        };
        if user.id.as_ref().is_none_or(String::is_empty) {
            return Err(Error::Invalid("missing signed-in user"));
        }
        let limit = self.remaining()?;
        let _refresh = tokio::select! {
            _ = cancelled.wait_for(|done| *done) => return Err(Error::Invalid("sign-in cancelled")),
            held = tokio::time::timeout(limit, self.session.api.replacing()) => held.map_err(|_| Error::Timeout)?,
        };
        let _guard = self
            .session
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        self.remaining()?;
        if self.cancel.0.send_replace(true) {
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
    #[test]
    fn keeps_the_cookies_a_browser_would_send() {
        let cookie = |text: &str| Cookie::parse(text.to_owned()).unwrap();
        let kept = session_cookies(
            [
                "at=parent; Domain=example.org",
                "at=own; Domain=app.example.org",
                "at=older; Domain=example.org",
                "rt=r; Domain=.example.org; Path=/api/v1/auth/refresh",
                "dev=other; Domain=other.org",
                "dev=; Domain=example.org",
                "theme=dark; Domain=example.org",
                "dev=none",
            ]
            .map(cookie),
            "app.example.org",
        )
        .unwrap();
        assert_eq!(
            kept.iter()
                .map(|c| (c.name(), c.value()))
                .collect::<Vec<_>>(),
            [("at", "own"), ("rt", "r")]
        );
        let twice = ["at=a; Domain=example.org", "at=b; Domain=.example.org"];
        assert!(session_cookies(twice.map(cookie), "app.example.org").is_err());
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
    async fn closing_guest_interrupts_verification_without_saving() {
        let started = Arc::new(tokio::sync::Notify::new());
        let signal = started.clone();
        let server = TestServer::start(move |_| {
            signal.notify_one();
            vec![crate::test_server::Step::Wait(30_000)]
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
        let attempt = profile.start_sign_in().unwrap();
        let cancel = attempt.cancellation();
        let pending = tokio::spawn(attempt.finish(cookies()));
        tokio::time::timeout(Duration::from_secs(5), started.notified())
            .await
            .unwrap();
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(2), pending)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(result, Err(Error::Invalid("sign-in cancelled"))));
        let url = Url::parse(&format!("{}/api/v1/auth/refresh", server.url)).unwrap();
        assert!(profile.jar.sent_to(&url).is_empty());
        assert!(session().jar.sent_to(&url).is_empty());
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
