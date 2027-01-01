// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Profile selection, authentication and sign-out.
use super::*;

fn profiles(p: &Profiles) -> Update {
    let mut list = p.list();
    if let Some(server) = p.locked_server() {
        for row in &mut list.profiles {
            row.server_url = server.into();
        }
    }
    Update::Profiles(
        list.active().server_url.clone(),
        list.profiles,
        p.locked_server().is_some(),
    )
}

struct Adding {
    previous: String,
    id: String,
}
impl Adding {
    fn start(p: &mut Profiles) -> Result<Self> {
        let previous = p.list().active_profile_id;
        let id = p.add("")?.active_profile_id;
        Ok(Self { previous, id })
    }
    fn cancel(&self, p: &mut Profiles) -> Result<bool> {
        let list = p.list();
        if list.active_profile_id != self.id || list.active().account.is_some() {
            return Ok(false);
        }
        let after = p.remove(&self.id, &self.previous)?;
        Ok(after.active_profile_id != self.id)
    }
}

fn account_label(user: &r::AuthenticatedUser, server: &str) -> String {
    let name = [user.name.as_deref(), user.email.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("Profile");
    let host = server
        .split_once("://")
        .map_or(server, |(_, s)| s)
        .trim_end_matches('/');
    format!("{name} · {host}")
}

#[test]
fn added_profile_returns_to_the_selected_account() {
    let root = std::env::temp_dir().join(format!("profiles-{}", getrandom::u64().unwrap()));
    let mut p = Profiles::open(root.clone()).unwrap();
    let first = p.list().active_profile_id;
    let second = p.add("Work").unwrap().active_profile_id;
    let adding = Adding::start(&mut p).unwrap();
    assert_ne!(p.list().active().label, "New profile");
    p.activate(&first).unwrap();
    assert!(!adding.cancel(&mut p).unwrap());
    p.activate(&adding.id).unwrap();
    assert!(adding.cancel(&mut p).unwrap());
    assert_eq!(p.list().active_profile_id, second);
    assert_eq!(p.list().profiles.len(), 2);
    assert!(!adding.cancel(&mut p).unwrap());
    std::fs::remove_dir_all(root).unwrap();
    let mut user = r::AuthenticatedUser::default();
    assert_eq!(account_label(&user, "local"), "Profile · local");
    user.email = Some("bob@example.org".into());
    user.name = Some(" ".into());
    assert_eq!(
        account_label(&user, "https://a.test/"),
        "bob@example.org · a.test"
    );
    user.name = Some("Bob".into());
    assert_eq!(account_label(&user, "https://a.test/b"), "Bob · a.test/b");
}

pub(super) async fn run(
    mut profiles_store: Profiles,
    rx: Receiver<Command>,
    out: Sender<Update>,
    notifications: Option<system::Events>,
) -> Result<()> {
    let mut restore = true;
    let mut last: Option<Left> = None;
    let list = profiles_store.list();
    let mut adding = (client::profiles::can_discard_active_profile(Some(&list.state()))
        && list.active().account.is_none())
    .then(|| Adding {
        id: list.active_profile_id.clone(),
        previous: list
            .profiles
            .iter()
            .rev()
            .find(|p| p.id != list.active_profile_id)
            .map(|p| p.id.clone())
            .unwrap_or_default(),
    });
    loop {
        let _ = out.send(profiles(&profiles_store)).await;
        let _ = out.send(Update::CanCancel(adding.is_some())).await;
        // This scope owns the requests. Leaving it cancels every outstanding
        // lookup before a new profile or login can consume its answers.
        let mut reads = ProfileReads::default();
        reads.refresh(&mut profiles_store, false);
        let mut unreachable = false;
        let login = if restore {
            restore = false;
            match identify(&mut profiles_store, &out).await {
                Err(Error::Maintenance(body)) if body["error"]["reason"] == "maintenance" => {
                    let session = profiles_store.active()?;
                    wait_for_service(&session.api, body, &out).await;
                    restore = true;
                    continue;
                }
                result => {
                    unreachable = result.as_ref().is_err_and(away);
                    result.ok()
                }
            }
        } else {
            None
        };
        let login = match login {
            Some(user) => Ok(user),
            None if unreachable => {
                let _ = out.send(Update::Notice(UNREACHABLE.into())).await;
                reach(&mut profiles_store, &out, &rx, &mut reads).await
            }
            None => Err(reads.wait(&mut profiles_store, &rx, &out).await),
        };
        let user = match login {
            Ok(user) => user,
            Err(cmd) => {
                let Some(cmd) = cmd else { break };
                let (url, method) = match cmd {
                    Command::ProbeMaintenance(url, body) => {
                        if let Ok(api) = Api::new(&url) {
                            wait_for_service(&api, body, &out).await;
                            let _ = out.send(Update::RetryProbe).await;
                        }
                        continue;
                    }
                    Command::Add => {
                        match Adding::start(&mut profiles_store) {
                            Ok(new) => adding = Some(new),
                            Err(e) => unsaved(e, &out).await,
                        }
                        continue;
                    }
                    Command::CancelAdd => {
                        if let Some(pending) = &adding {
                            match pending.cancel(&mut profiles_store) {
                                Ok(true) => {
                                    let _ = out.send(Update::Removed(pending.id.clone())).await;
                                    restore = true;
                                    adding = None;
                                }
                                Ok(false) => adding = None,
                                Err(e) => {
                                    let _ = out.send(Update::LoginEnded(Some(e.to_string()))).await;
                                }
                            }
                        }
                        continue;
                    }
                    Command::Activate(id) => {
                        match profiles_store.activate(&id) {
                            Ok(_) => adding = None,
                            Err(e) => unsaved(e, &out).await,
                        }
                        restore = true;
                        continue;
                    }
                    // Asked for as the server ended the session by itself.
                    Command::Logout | Command::AccountGone => {
                        if let Some(left) = last.take() {
                            left.forget(&profiles_store, &out).await;
                        }
                        continue;
                    }
                    Command::Login(url, secret) => (url, SignIn::Password(secret)),
                    Command::Browser(url, provider) => (url, SignIn::Provider(provider)),
                    _ => continue,
                };
                match login_user(&mut profiles_store, &url, method, &out).await {
                    Ok(u) => u,
                    Err(Error::Maintenance(body)) if body["error"]["reason"] == "maintenance" => {
                        let _ = out.send(Update::LoginEnded(None)).await;
                        let session = profiles_store.active()?;
                        wait_for_service(&session.api, body, &out).await;
                        restore = true;
                        continue;
                    }
                    Err(e) => {
                        let message = login_error(e);
                        let _ = out.send(Update::LoginEnded(message)).await;
                        continue;
                    }
                }
            }
        };
        let mut session = profiles_store.active()?;
        if adding.take().is_some_and(|new| new.id == session.id)
            && let Err(error) =
                profiles_store.rename(&session.id, &account_label(&user, session.api.server()))
        {
            let _ = out.send(Update::Notice(error.to_string())).await;
        }
        let _ = out.send(Update::CanCancel(false)).await;
        session.api = session.api.for_account(
            user.additional
                .get("accountId")
                .and_then(serde_json::Value::as_str),
        );
        let _ = out.send(profiles(&profiles_store)).await;
        if let Some(left) = last.take() {
            left.released().await;
        }
        // Before anything of this person's is read: whoever was here last may
        // have gone without signing out.
        let root = profiles_store.root().to_owned();
        let (owner, _) = client::local::person(&user);
        if !owner.is_empty()
            && let Err(e) =
                client::local::forget_others(&root, &session.id, session.api.server(), owner)
        {
            not_deleted(e, &out).await;
        }
        let drafts = match crate::drafts::Drafts::open(&root, &session, &user, out.clone()) {
            Ok(drafts) => drafts,
            Err(e) => {
                let _ = out
                    .send(Update::Notice(format!("Local drafts unavailable. {e}")))
                    .await;
                Default::default()
            }
        };
        let local = device::open(&root, &session.id, &session.api, &user)
            .inspect_err(|_| eprintln!("Could not open local device settings"))
            .ok();
        crate::screens::account_notifications::restore(&session.id, local.as_ref());
        let landing = crate::screens::account::landing(&user);
        let organization = joined(&user);
        let banners = crate::shell::Banners::from_user(&user);
        let closed = !banners.pages.is_empty();
        let _ = out.send(Update::Banners(banners)).await;
        let mut links = Index::default();
        links
            .origins
            .push(session.api.server().trim_end_matches('/').into());
        links.origins.extend(user.app_origins.unwrap_or_default());
        links.projects = user
            .addons
            .as_ref()
            .is_some_and(|a| a.iter().any(|s| s == "projects"));
        let teams = user
            .addons
            .as_ref()
            .is_some_and(|a| a.iter().any(|s| s == "teams"));
        let display_name = [user.name.as_deref(), user.email.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("Account")
            .to_owned();
        let _ = out
            .send(Update::Signed(
                user.id.unwrap_or_default(),
                display_name,
                session.api.clone(),
                session.id.clone(),
                drafts,
                landing,
                user.addons.unwrap_or_default(),
                user.linked_addons,
            ))
            .await;
        reads
            .sessions
            .insert(session.id.clone(), session.api.clone());
        let next = if closed {
            // Settings, billing and switching profiles remain available, but
            // a closed account cannot read a board or open a workspace stream.
            restricted(&mut profiles_store, &mut reads, &session, &rx, &out, local).await
        } else {
            online(
                &mut profiles_store,
                &mut reads,
                &session,
                &rx,
                &out,
                notifications.as_ref(),
                local,
                links,
                teams,
                organization,
            )
            .await?
        };
        drop(reads);
        if next.is_none() && !rx.is_closed() {
            expire_pages(&profiles_store, &session, &out).await;
        }
        if !rx.is_closed()
            && let Some(events) = &notifications
        {
            events.send(system::Event::SignedOut);
        }
        let _ = out.send(Update::SignedOut(next.is_none())).await;
        let (held, gone) = async_channel::bounded(1);
        let _ = out.send(Update::Released(held)).await;
        let left = Left { session, gone };
        match next {
            Some(Command::Activate(id)) => {
                if let Err(e) = profiles_store.activate(&id) {
                    unsaved(e, &out).await;
                }
                restore = true
            }
            Some(Command::Add) => match Adding::start(&mut profiles_store) {
                Ok(new) => adding = Some(new),
                Err(e) => {
                    unsaved(e, &out).await;
                    restore = true
                }
            },
            Some(Command::Logout | Command::AccountGone) => {
                left.forget(&profiles_store, &out).await;
                continue;
            }
            None if rx.is_closed() => break,
            _ => {}
        }
        last = Some(left);
    }
    Ok(())
}
/// A session that is over, and whose window may still be writing.
struct Left {
    session: Session,
    gone: Receiver<()>,
}
impl Left {
    /// Wait until the window has let go of this person's drafts: written
    /// later, they would come back. A window that hangs is not waited for.
    async fn released(&self) {
        let wait = std::time::Duration::from_secs(10);
        let _ = tokio::time::timeout(wait, self.gone.recv()).await;
    }
    /// The person asked to go, so what is theirs in this profile goes too.
    async fn forget(self, profiles: &Profiles, out: &Sender<Update>) {
        self.released().await;
        let Session { id, api, .. } = &self.session;
        if let Err(e) = client::local::forget_person(profiles.root(), id, api.server()) {
            not_deleted(e, out).await;
        }
    }
}
async fn not_deleted(error: Error, out: &Sender<Update>) {
    let notice = format!("Could not delete everything the last person left here: {error}");
    let _ = out.send(Update::Notice(notice)).await;
}
/// End the session as the web does: one the server did not confirm is still
/// there, and nothing of it is lost. True once it is over.
pub(super) async fn sign_out(session: &Session, cmd: &Command, out: &Sender<Update>) -> bool {
    let ended = session.sign_out(matches!(cmd, Command::AccountGone)).await;
    if ended.is_err() {
        let _ = out.send(Update::StillSigned).await;
    }
    ended.is_ok()
}
/// Shown until the server answers.
pub(crate) const UNREACHABLE: &str = "Could not reach the server. Trying again…";
/// The list of profiles could not be written. The account in use stays.
async fn unsaved(error: Error, out: &Sender<Update>) {
    let _ = out
        .send(Update::Failed(
            None,
            format!("Could not change the profile: {error}"),
        ))
        .await;
}
/// Whether the server gave no answer about the session, which may well be good.
fn away(error: &Error) -> bool {
    matches!(
        error,
        Error::Network(_) | Error::Timeout | Error::Maintenance(_) | Error::Http(500..=599, _)
    )
}
const RETRY: std::time::Duration = if cfg!(test) {
    std::time::Duration::from_millis(20)
} else {
    std::time::Duration::from_secs(5)
};
async fn expire_pages(profiles: &Profiles, session: &Session, out: &Sender<Update>) {
    if let Err(e) = client::local::forget_pages(profiles.root(), &session.id, session.api.server())
    {
        not_deleted(e, out).await;
    }
}
async fn identify(profiles: &mut Profiles, out: &Sender<Update>) -> Result<r::AuthenticatedUser> {
    let result = profiles.identify().await;
    if matches!(result, Err(Error::Expired)) {
        let session = profiles.active()?;
        expire_pages(profiles, &session, out).await;
    }
    result
}
/// Ask again until the server answers for the saved session, or the person
/// does something else: that command, or None when the window has gone.
async fn reach(
    profiles: &mut Profiles,
    out: &Sender<Update>,
    rx: &Receiver<Command>,
    reads: &mut ProfileReads,
) -> std::result::Result<r::AuthenticatedUser, Option<Command>> {
    loop {
        if let Ok(cmd) = tokio::time::timeout(RETRY, reads.wait(profiles, rx, out)).await {
            return Err(cmd);
        }
        match identify(profiles, out).await {
            Ok(user) => return Ok(user),
            Err(error) if away(&error) => {}
            Err(_) => return Err(reads.wait(profiles, rx, out).await),
        }
    }
}
fn provider_request(
    mut request: client::sign_in::Start,
    token: &str,
) -> Result<client::sign_in::Start> {
    // The consent cookie must be set in the same temporary browser store
    // as the provider redirect. Never put the private token in a query.
    if let Some(fragment) = token.strip_prefix("invitation#").filter(|f| !f.is_empty()) {
        request
            .url
            .path_segments_mut()
            .map_err(|_| Error::Invalid("Invalid login URL"))?
            .pop()
            .push("organization-invitation");
        request.url.set_fragment(Some(fragment));
        return Ok(request);
    }
    // Only paths on the selected server are valid provider destinations.
    let (provider, region) = token.split_once('?').unwrap_or((token, ""));
    if !provider.is_empty() {
        let mut path = request
            .url
            .path_segments_mut()
            .map_err(|_| Error::Invalid("Invalid login URL"))?;
        path.pop().extend(["api", "v1", "auth"]);
        if client::auth::OAUTH_PROVIDERS.contains(&provider) {
            path.push(provider);
        } else if let Some(id) = provider.strip_prefix("oauth2/").filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        }) {
            path.extend(["oauth2", id]);
        } else {
            return Err(Error::Invalid("Unknown sign-in provider"));
        }
        path.push("login");
    }
    if !region.is_empty() {
        request.url.query_pairs_mut().append_pair("region", region);
    }
    Ok(request)
}

#[test]
fn provider_routes_are_bound_to_the_server() {
    let request = client::sign_in::start("https://server.test").unwrap();
    assert_eq!(
        provider_request(request.clone(), "").unwrap().url,
        request.url
    );
    let invite = provider_request(request.clone(), "invitation#private").unwrap();
    assert_eq!(
        invite.url.as_str(),
        "https://server.test/organization-invitation#private"
    );
    for provider in client::auth::OAUTH_PROVIDERS {
        let route = provider_request(request.clone(), provider).unwrap();
        assert_eq!(
            route.url.as_str(),
            format!("https://server.test/api/v1/auth/{provider}/login")
        );
        assert_eq!(route.allowed_host, request.allowed_host);
        assert_eq!(route.deadline, request.deadline);
    }
    assert!(provider_request(request.clone(), "oauth2/../login").is_err());
    assert_eq!(
        provider_request(request.clone(), "oauth2/company?eu")
            .unwrap()
            .url
            .as_str(),
        "https://server.test/api/v1/auth/oauth2/company/login?region=eu"
    );
    assert!(provider_request(request, "https://elsewhere.test/").is_err());
}
pub(crate) fn login_error(error: Error) -> Option<String> {
    match error {
        Error::Invalid(guest::CANCELLED) => None,
        Error::Invalid(reason) => Some(reason.into()),
        Error::Network(_) | Error::Timeout => Some("Connection Error".into()),
        Error::Http(429, _) => Some("Too many attempts. Try again later.".into()),
        Error::Http(status, body) => Some(
            body["error"]["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if status == 401 {
                    "Invalid Token"
                } else {
                    "Sign-in failed."
                })
                .to_owned(),
        ),
        _ => Some(error.to_string()),
    }
}

#[test]
fn login_errors_keep_the_reason_without_the_response_envelope() {
    use serde_json::json;
    for (error, message) in [
        (Error::Invalid(guest::CANCELLED), None),
        (
            Error::Invalid("Cancelled by server"),
            Some("Cancelled by server"),
        ),
        (
            Error::Network("request URL".into()),
            Some("Connection Error"),
        ),
        (Error::Timeout, Some("Connection Error")),
        (
            Error::Http(401, json!({"error":"invalid root token"})),
            Some("invalid root token"),
        ),
        (
            Error::Http(403, json!({"error":{"message":"Access denied"}})),
            Some("Access denied"),
        ),
        (Error::Http(401, json!({})), Some("Invalid Token")),
        (
            Error::Http(500, json!({"error":" "})),
            Some("Sign-in failed."),
        ),
        (
            Error::Http(429, json!({})),
            Some("Too many attempts. Try again later."),
        ),
        (Error::Expired, Some("session expired")),
    ] {
        assert_eq!(login_error(error).as_deref(), message);
    }
}
enum SignIn {
    Password(String),
    Provider(String),
}

async fn login_user(
    p: &mut Profiles,
    url: &str,
    method: SignIn,
    out: &Sender<Update>,
) -> Result<r::AuthenticatedUser> {
    if p.locked_server().is_none() {
        p.choose(url.trim()).await?;
    }
    let session = p.active()?;
    match method {
        SignIn::Password(secret) => {
            session.password(&secret).await?;
        }
        SignIn::Provider(provider) => {
            let attempt = session.start_sign_in()?;
            let request = provider_request(attempt.request.clone(), &provider)?;
            let deadline = request.deadline;
            let (reply, result) = tokio::sync::oneshot::channel();
            let login = guest::SignIn::new(request, move |outcome| {
                // A timeout drops the receiver before the browser closes.
                let _ = reply.send(outcome);
            });
            out.send(Update::Browser(login))
                .await
                .map_err(|_| Error::Invalid("Sign-in closed"))?;
            let cookies = tokio::time::timeout(
                deadline.saturating_duration_since(std::time::Instant::now()),
                result,
            )
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(|_| Error::Invalid("Sign-in closed"))?
            .map_err(Error::Invalid)?;
            attempt.finish(cookies).await?;
        }
    }
    p.identify().await
}

#[tokio::test]
async fn closing_the_browser_cancels_the_pending_provider_login() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|request| {
        assert_eq!(request.target, "/api/v1/auth/config");
        reply("200 OK", &[], r#"{"rootLoginEnabled":true}"#)
    })
    .await;
    let root = std::env::temp_dir().join(format!("provider-{}", getrandom::u64().unwrap()));
    let mut profiles = Profiles::open(root.clone()).unwrap();
    let (out, events) = async_channel::bounded(1);
    let attempt = login_user(
        &mut profiles,
        &server.url,
        SignIn::Provider(String::new()),
        &out,
    );
    let close = async {
        let Ok(Update::Browser(login)) = events.recv().await else {
            panic!("expected a browser sign-in");
        };
        drop(login);
    };
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        tokio::join!(attempt, close)
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(Error::Invalid(guest::CANCELLED))));
    drop(profiles);
    std::fs::remove_dir_all(root).unwrap();
}
