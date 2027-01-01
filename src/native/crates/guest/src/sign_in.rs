// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Only a native caller can supply the one-shot reply. The profile worker owns
//! verification. No session, application cookie jar or IPC is exposed here.
use crate::{child::Child, policy};
use client::sign_in::{Cookie, Start, session_cookies};
use std::time::{Duration, Instant};
use url::Url;

/// Selected server cookies for verification or a sign-in failure.
pub type Outcome = Result<Vec<Cookie>, &'static str>;
/// The panel closed before the attempt finished.
pub const CANCELLED: &str = "Sign-in cancelled";
const TIMEOUT: &str = "Sign-in timed out";
const UNAVAILABLE: &str = "Cannot open the sign-in page";

/// The selected region has no account for this identity.
pub const NO_ACCOUNT: &str = "No account in this region";
/// The server has disabled registration.
pub const SIGNUPS_OFF: &str = "Sign-ups are closed";
fn login_error(url: &Url) -> Option<&'static str> {
    if !url.path().ends_with("/login") {
        return None;
    }
    let (_, code) = url.query_pairs().find(|(k, _)| k == "error")?;
    match code.as_ref() {
        "noAccountInRegion" => Some(NO_ACCOUNT),
        "signUpsOff" => Some(SIGNUPS_OFF),
        "signInUnavailable" => {
            Some("The server can't check who is signed in right now. You may still be signed in.")
        }
        _ => None,
    }
}
#[test]
fn only_known_sign_in_errors() {
    for (suffix, expected) in [
        ("/login?error=noAccountInRegion", Some(NO_ACCOUNT)),
        ("/login?error=signUpsOff", Some(SIGNUPS_OFF)),
        ("/login?error=arbitrary", None),
        ("/other?error=noAccountInRegion", None),
    ] {
        assert_eq!(
            login_error(&Url::parse(&format!("https://server.test{suffix}")).unwrap()),
            expected
        )
    }
}
/// A private attempt whose reply is cancelled on drop.
pub struct SignIn {
    start: Start,
    reply: Option<Box<dyn FnOnce(Outcome) + Send>>,
    next: Instant,
    #[cfg(target_os = "macos")]
    pending: Option<std::sync::mpsc::Receiver<Vec<Cookie>>>,
}
impl SignIn {
    /// Pair a time-limited client request with its one-shot reply.
    pub fn new(start: Start, reply: impl FnOnce(Outcome) + Send + 'static) -> Self {
        Self {
            start,
            reply: Some(Box::new(reply)),
            next: Instant::now(),
            #[cfg(target_os = "macos")]
            pending: None,
        }
    }
    pub(crate) fn address(&self) -> &str {
        self.start.url.as_str()
    }
    pub(crate) fn check(&self, now: Instant) -> Result<(), &'static str> {
        if now >= self.start.deadline {
            return Err(TIMEOUT);
        }
        if !policy::web(self.address())
            || self.start.url.host_str() != Some(self.start.allowed_host.as_str())
            || self.start.cookie_names != [client::auth::AUTH_COOKIE]
        {
            return Err(UNAVAILABLE);
        }
        Ok(())
    }
    pub(crate) fn finish(mut self, result: Outcome) {
        if let Some(reply) = self.reply.take() {
            reply(result)
        }
    }

    // Run from the GPUI timer, never inside a webview navigation callback.
    // Inspect the whole private jar: the refresh cookie has its own path.
    pub(crate) fn poll(&mut self, child: &Child, now: Instant) -> Option<Outcome> {
        if let Err(reason) = self.check(now) {
            return Some(Err(reason));
        }
        if !child.is_sign_in() {
            return Some(Err(UNAVAILABLE));
        }
        if now < self.next {
            return None;
        }
        self.next = now + Duration::from_millis(200);
        let current = child.web.url().ok().and_then(|url| Url::parse(&url).ok());
        let current = current.filter(|url| url.origin() == self.start.url.origin())?;
        if let Some(reason) = login_error(&current) {
            return Some(Err(reason));
        }
        #[cfg(target_os = "macos")]
        let cookies = {
            use std::sync::mpsc::TryRecvError;
            let pending = self
                .pending
                .get_or_insert_with(|| super::macos::cookies(&child.web));
            match pending.try_recv() {
                Ok(cookies) => {
                    self.pending = None;
                    cookies
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => return Some(Err("Cannot read sign-in cookies")),
            }
        };
        #[cfg(not(target_os = "macos"))]
        let cookies = match child.web.cookies() {
            Ok(cookies) => cookies,
            Err(_) => return Some(Err("Cannot read sign-in cookies")),
        };
        if let Err(reason) = self.check(Instant::now()) {
            return Some(Err(reason));
        }
        select(&self.start, cookies)
    }
}
impl Drop for SignIn {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            reply(Err(CANCELLED))
        }
    }
}

fn select(start: &Start, cookies: Vec<Cookie>) -> Option<Outcome> {
    let now = wry::cookie::time::OffsetDateTime::now_utc();
    let live = cookies.into_iter().filter(|cookie| {
        cookie
            .expires_datetime()
            .is_none_or(|expires| expires > now)
            && cookie.max_age().is_none_or(|age| age.is_positive())
            && (cookie.secure() != Some(true) || start.url.scheme() == "https")
    });
    let Ok(selected) = session_cookies(live, &start.allowed_host) else {
        return Some(Err("Ambiguous sign-in cookies"));
    };
    selected
        .iter()
        .any(|c| start.cookie_names.contains(&c.name()))
        .then_some(Ok(selected))
}

/// Keep the private engine's user-data directory alive until after the
/// webview and context drop. WebView2 may briefly retain file handles.
pub(crate) struct Temporary(pub tempfile::TempDir);
#[cfg(target_os = "windows")]
impl Drop for Temporary {
    fn drop(&mut self) {
        let path = self.0.path().to_owned();
        if std::fs::remove_dir_all(&path).is_err() {
            std::thread::spawn(move || {
                for _ in 0..100 {
                    std::thread::sleep(Duration::from_millis(100));
                    if !path.exists() || std::fs::remove_dir_all(&path).is_ok() {
                        break;
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn start() -> Start {
        client::sign_in::start("https://auth.example.org").unwrap()
    }
    fn cookie(name: &'static str, host: &'static str) -> Cookie {
        Cookie::build((name, "value")).domain(host).build()
    }
    #[test]
    fn only_a_current_server_session_completes_the_request() {
        let start = start();
        let access = cookie("at", "AUTH.EXAMPLE.ORG");
        let mut expired = access.clone();
        expired.make_removal();
        let mut empty = access.clone();
        empty.set_value("");
        let mut jar = vec![
            empty,
            expired,
            Cookie::new("at", "missing-domain"),
            cookie("at", "sibling.example.org"),
            cookie("at", "provider.auth.example.org"),
            cookie("at", "auth.example.org.example.net"),
            cookie("other", "auth.example.org"),
            cookie("rt", "auth.example.org"),
        ];
        assert!(select(&start, jar.clone()).is_none());
        jar.push(access.clone());
        assert_eq!(select(&start, jar.clone()).unwrap().unwrap().len(), 2);
        jar.push(access);
        assert!(select(&start, jar).unwrap().is_err());
    }
    /// A hosted server sets its session cookies for the parent domain, and
    /// the engine reports them without the leading dot.
    #[test]
    fn a_parent_domain_session_completes_the_request() {
        let start = client::sign_in::start("https://app.example.org").unwrap();
        let jar = vec![cookie("at", "example.org"), cookie("rt", "example.org")];
        assert_eq!(select(&start, jar).unwrap().unwrap().len(), 2);
        // The host's own cookie wins over the domain's, in either order.
        for jar in [
            ["example.org", "app.example.org"],
            ["app.example.org", "example.org"],
        ] {
            let kept = select(&start, jar.map(|d| cookie("at", d)).to_vec())
                .unwrap()
                .unwrap();
            assert_eq!(kept.len(), 1);
            assert_eq!(kept[0].domain(), Some("app.example.org"));
        }
    }
    #[test]
    fn cancellation_deadline_and_invalid_requests_fail_closed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut login = SignIn::new(start(), move |outcome| tx.send(outcome).unwrap());
        assert!(login.check(Instant::now()).is_ok());
        assert_eq!(login.check(login.start.deadline), Err(TIMEOUT));
        login.start.allowed_host = "example.org".into();
        assert_eq!(login.check(Instant::now()), Err(UNAVAILABLE));
        login.start = start();
        login.start.cookie_names = &["other"];
        assert_eq!(login.check(Instant::now()), Err(UNAVAILABLE));
        drop(login);
        assert_eq!(rx.recv().unwrap().unwrap_err(), CANCELLED);
        assert!(rx.recv().is_err());
        let (tx, rx) = std::sync::mpsc::channel();
        SignIn::new(start(), move |outcome| tx.send(outcome).unwrap()).finish(Err(TIMEOUT));
        assert_eq!(rx.recv().unwrap().unwrap_err(), TIMEOUT);
        assert!(rx.recv().is_err());
    }
}
