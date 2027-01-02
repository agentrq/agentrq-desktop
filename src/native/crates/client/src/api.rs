// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A request owns its parameters. Drop its send future (or abort its task)
//! to cancel, including while waiting for another request to renew the session.
use crate::{
    server_config,
    upstream::{self, BodyLimits},
};
use agentrq_desktop_core::protocol::{self, ProxyError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;
use url::Url;

/// A request, session or storage failure. HTTP errors retain the server payload.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid server or route: {0}")]
    Invalid(&'static str),
    #[error("This workspace has moved.")]
    WorkspaceMerged(String, String),
    #[error("session expired")]
    Expired,
    #[error("The server has no connection to its database. Your messages are kept.")]
    DatabaseAway,
    #[error("maintenance or temporary outage")]
    Maintenance(Value),
    #[error("{}", self.archived_message().map_or_else(|| format!("HTTP {}: {}", .0, .1), str::to_owned))]
    Http(u16, Value),
    #[error("Too many requests. Try again in {0} second{suffix}.", suffix = if *.0 == 1 { "" } else { "s" })]
    RateLimited(u64),
    #[error("request timed out")]
    Timeout,
    #[error("transfer exceeds size limit")]
    TooLarge,
    #[error("connection failed: {0}")]
    Network(String),
    #[error("invalid payload: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
impl Error {
    /// The archive refusal has no machine-readable reason. Other conflicts
    /// (including account changes) must keep their own recovery paths.
    pub fn archived_message(&self) -> Option<&str> {
        let Self::Http(409, body) = self else {
            return None;
        };
        body["error"]["message"]
            .as_str()
            .or_else(|| body["error"].as_str())
            .filter(|s| *s == "workspace is archived and read-only")
    }
}

impl From<ProxyError> for Error {
    fn from(e: ProxyError) -> Self {
        match e {
            ProxyError::Timeout | ProxyError::Stalled => Self::Timeout,
            ProxyError::TooLarge => Self::TooLarge,
            ProxyError::Unreachable(s) => Self::Network(s),
            ProxyError::Forbidden | ProxyError::NoServer => Self::Invalid("forbidden path"),
        }
    }
}
/// Result returned by the profile and request APIs.
pub type Result<T> = std::result::Result<T, Error>;

/// Transfer metadata for exports, previews and the attachment cache.
/// Only presentation headers are exposed. Session cookies stay private.
#[derive(Debug)]
pub struct Response<T> {
    pub status: u16,
    pub body: T,
    pub content_type: Option<String>,
    pub disposition: Option<String>,
    pub notes: Vec<ExportNote>,
}
/// A server note accompanying an exported archive.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportNote {
    pub text: String,
    pub link: Option<String>,
    pub link_text: Option<String>,
}
/// The first explicit account refusal reported for this page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountRefusal {
    AnotherAccount,
    NotAllowed,
}

/// Server-wide notices must reach the shell even when a page made the call.
#[derive(Clone, Debug, PartialEq)]
pub enum PageNotice {
    RateLimited(String),
    Maintenance(Value),
    Closed { page: String, message: String },
}

/// Clones share a cookie jar and a single refresh flight. Create one per profile.
#[derive(Clone)]
pub struct Api {
    pub(crate) base: String,
    pub(crate) http: reqwest::Client,
    generation: Arc<Mutex<u64>>,
    resume: Arc<Mutex<Option<tokio::time::Instant>>>,
    notices: tokio::sync::watch::Sender<Option<PageNotice>>,
    refusal: Arc<std::sync::OnceLock<AccountRefusal>>,
    pub(crate) page_account: Option<String>,
}
impl Api {
    /// Create an isolated client with an in-memory cookie jar.
    ///
    /// # Errors
    /// Returns an error for invalid server addresses or transport setup failures.
    pub fn new(server: &str) -> Result<Self> {
        Self::build(server, reqwest::Client::builder().cookie_store(true))
    }
    pub(crate) fn build(server: &str, builder: reqwest::ClientBuilder) -> Result<Self> {
        let base = server_config::normalize_server_url(server).map_err(Error::Invalid)?;
        let parsed = Url::parse(&base).map_err(|_| Error::Invalid("bad server"))?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(Error::Invalid("credentials in server URL"));
        }
        let http = builder
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| Error::Network(e.to_string()))?;
        Ok(Self {
            http,
            base,
            generation: Default::default(),
            resume: Default::default(),
            notices: tokio::sync::watch::channel(None).0,
            refusal: Default::default(),
            page_account: None,
        })
    }
    /// Return the normalized server address, including its base path.
    pub fn server(&self) -> &str {
        &self.base
    }

    /// Bind this session clone to the organization selected at sign-in.
    /// Existing clones keep their page identity across account switches.
    pub fn for_account(mut self, id: Option<&str>) -> Self {
        self.notices = tokio::sync::watch::channel(None).0;
        self.refusal = Default::default();
        self.page_account = id.filter(|id| !id.is_empty()).map(str::to_owned);
        self
    }
    /// The organization bound to this signed-in page, if any.
    pub fn page_account(&self) -> Option<&str> {
        self.page_account.as_deref()
    }
    /// Subscribe to maintenance and account closure notices for this page.
    pub fn page_notices(&self) -> tokio::sync::watch::Receiver<Option<PageNotice>> {
        self.notices.subscribe()
    }
    fn note_page(&self, status: u16, closed: bool, body: &Value) {
        let notice = if status == 503 && body["error"]["reason"] == "maintenance" {
            PageNotice::Maintenance(body["maintenance"].clone())
        } else if closed
            && let Some(page) = body["error"]["page"]
                .as_str()
                .filter(|p| p.starts_with('/') && !p.starts_with("//"))
        {
            PageNotice::Closed {
                page: page.into(),
                message: body["error"]["message"].as_str().unwrap_or_default().into(),
            }
        } else {
            return;
        };
        // No listeners remain once the page has closed.
        let _ = self.notices.send(Some(notice));
    }
    /// Read the first refusal without clearing it.
    pub fn account_refusal(&self) -> Option<AccountRefusal> {
        self.refusal.get().copied()
    }
    pub(crate) fn note_refusal(&self, status: u16, reason: Option<&str>) {
        let reason = match (status, reason) {
            (409, Some("another_account")) => AccountRefusal::AnotherAccount,
            (403, Some("account_not_allowed")) => AccountRefusal::NotAllowed,
            _ => return,
        };
        // The first refusal determines the page action.
        let _ = self.refusal.set(reason);
    }
    fn headers(&self, explicit: &[(String, String)]) -> Vec<(String, String)> {
        let mut headers = explicit.to_vec();
        if let Some(id) = &self.page_account
            && !headers.iter().any(|(k, _)| k == "x-agentrq-page-account")
        {
            headers.push(("x-agentrq-page-account".into(), id.clone()));
        }
        headers
    }

    fn prepare<T>(&self, req: &mut Request<T>) -> Result<reqwest::RequestBuilder> {
        let mut url = Url::parse(&format!("{}{}", self.base, req.path))
            .map_err(|_| Error::Invalid("bad path"))?;
        if !req.query.is_empty() {
            url.query_pairs_mut().extend_pairs(&req.query);
        }
        let body = req
            .body
            .take()
            .transpose()
            .map_err(|_| Error::Invalid("cannot encode request"))?;
        if body.as_ref().is_some_and(|b| b.len() as u64 > req.upload) {
            return Err(Error::TooLarge);
        }
        Ok(upstream::prepare(
            &self.http,
            req.method.clone(),
            url.as_str(),
            &self.headers(&req.headers),
            body,
        ))
    }

    // Session cookies put these requests in the browser bucket. A refusal
    // delays subsequent calls across all clones, without replaying a write.
    pub(crate) async fn wait_for_limit(&self) {
        loop {
            let until = *self.resume.lock().await;
            match until {
                Some(at) if at > tokio::time::Instant::now() => tokio::time::sleep_until(at).await,
                _ => return,
            }
        }
    }

    pub(crate) async fn limited(&self, header: Option<&str>) -> Error {
        let seconds = header
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(60)
            .max(1);
        let now = tokio::time::Instant::now();
        let until = now + Duration::from_secs(seconds.into());
        let mut resume = self.resume.lock().await;
        let deadline = resume.unwrap_or(now).max(until);
        *resume = Some(deadline);
        let error = Error::RateLimited((deadline - now).as_secs_f64().ceil() as u64);
        let _ = self
            .notices
            .send(Some(PageNotice::RateLimited(error.to_string())));
        error
    }

    async fn once<T>(
        &self,
        req: &Request<T>,
        request: reqwest::RequestBuilder,
    ) -> Result<Response<Vec<u8>>> {
        self.wait_for_limit().await;
        let reply = upstream::send_prepared(request, req.timeout_ms, req.limits).await?;
        if reply.status == 429 {
            return Err(self.limited(reply.header("retry-after")).await);
        }
        self.note_refusal(reply.status, reply.header("x-agentrq-refusal"));
        let content_type = reply.header("content-type").map(str::to_owned);
        let disposition = reply.header("content-disposition").map(str::to_owned);
        let notes = reply
            .header("x-agentrq-export-notes")
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let closed = reply.header("x-agentrq-account-state") == Some("closed");
        let reason = reply
            .header("x-agentrq-reason")
            .map(|v| v == "databaseAway");
        let bytes = reply.body?;
        let detail = || serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        match reply.status {
            200..=299 => Ok(Response {
                body: bytes,
                status: reply.status,
                content_type,
                disposition,
                notes,
            }),
            503 => {
                let body = detail();
                if reason.unwrap_or_else(|| body["error"]["reason"] == "databaseAway") {
                    return Err(Error::DatabaseAway);
                }
                self.note_page(503, closed, &body);
                Err(Error::Maintenance(body))
            }
            401 if req.renew => Err(Error::Expired),
            s => {
                let body = detail();
                if closed {
                    self.note_page(s, closed, &body);
                }
                Err(Error::Http(s, body))
            }
        }
    }
    pub(crate) async fn renew(&self, observed: u64) -> Result<()> {
        let mut current = self.generation.lock().await;
        if *current == observed {
            let mut refresh =
                Request::<Value>::new(http::Method::POST, "/api/v1/auth/refresh", &[]);
            refresh.renew = false;
            let request = self.prepare(&mut refresh)?;
            match self.once(&refresh, request).await {
                Err(Error::Http(401, _)) => return Err(Error::Expired),
                other => {
                    other?;
                }
            }
            *current += 1;
        }
        Ok(())
    }
    /// Send a sign-out, then `forget` the cookies, with refreshes held off:
    /// one sent in between would set new ones after the clear. Unless the
    /// account is `gone`, an answer that does not confirm it forgets nothing.
    pub(crate) async fn end_session<T>(
        &self,
        mut logout: Request<T>,
        gone: bool,
        forget: impl FnOnce(),
    ) -> Result<()> {
        let _refresh = self.generation.lock().await;
        let sent = match self.prepare(&mut logout) {
            Ok(request) => self.once(&logout, request).await,
            Err(error) => Err(error),
        };
        match sent {
            // A session that had ended is no session to end.
            Ok(_) | Err(Error::Expired | Error::Http(401, _)) => {}
            Err(_) if gone => {}
            Err(error) => return Err(error),
        }
        forget();
        Ok(())
    }
    /// Hold refreshes off while another session takes the place of this one. A
    /// refresh under way ends first: its cookies would otherwise arrive later
    /// and bring the old account back.
    pub(crate) async fn replacing(&self) -> impl Drop + use<> {
        let mut current = self.generation.clone().lock_owned().await;
        *current += 1;
        current
    }
    pub(crate) async fn generation(&self) -> u64 {
        *self.generation.lock().await
    }
}

/// Built by [crate::routes]. Query values and path segments are encoded separately.
#[must_use = "send the request or await its response"]
pub struct Request<T> {
    method: http::Method,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Option<serde_json::Result<Vec<u8>>>,
    upload: u64,
    limits: BodyLimits,
    timeout_ms: u64,
    renew: bool,
    valid: bool,
    decode: fn(Vec<u8>) -> Result<T>,
}
impl<T: DeserializeOwned> Request<T> {
    pub(crate) fn without_refresh(mut self) -> Self {
        self.renew = false;
        self
    }
    pub(crate) fn new(method: http::Method, template: &str, args: &[&str]) -> Self {
        let mut path = String::with_capacity(template.len());
        let mut parts = template.split('/');
        parts.next();
        let mut args = args.iter();
        let mut valid = true;
        for part in parts {
            path.push('/');
            if part.starts_with('{') {
                let Some(arg) = args.next() else {
                    valid = false;
                    break;
                };
                for (i, p) in arg.split('/').enumerate() {
                    if i > 0 {
                        valid &= part == "{path}";
                        path.push('/');
                    }
                    valid &= !p.is_empty() && !matches!(p, "." | "..") && !p.contains('\\');
                    path.extend(
                        url::form_urlencoded::byte_serialize(p.as_bytes())
                            .map(|x| if x == "+" { "%20" } else { x }),
                    );
                }
            } else {
                path.push_str(part)
            }
        }
        let renew = path.starts_with("/api/v1/")
            && !matches!(
                path.as_str(),
                "/api/v1/auth/root/login"
                    | "/api/v1/auth/config"
                    | "/api/v1/auth/refresh"
                    | "/api/v1/auth/logout"
            );
        Self {
            method,
            path,
            valid,
            renew,
            query: vec![],
            headers: vec![("x-requested-with".into(), "fetch".into())],
            body: None,
            limits: Default::default(),
            upload: protocol::MAX_PROXIED_BODY_BYTES,
            timeout_ms: protocol::PROXY_TIMEOUT_MS,
            decode: |b| {
                if b.is_empty() {
                    return Ok(serde_json::from_slice(b"null")
                        .or_else(|_| serde_json::from_slice(b"{}"))?);
                }
                Ok(serde_json::from_slice(&b)?)
            },
        }
    }
    /// Bind writes and replays to the account currently on screen.
    pub fn account(mut self, id: &str) -> Self {
        self.headers
            .push(("x-agentrq-page-account".into(), id.into()));
        self
    }
    /// Append one query pair, preserving order and duplicate keys.
    pub fn query(mut self, key: &str, value: impl ToString) -> Self {
        self.query.push((key.to_owned(), value.to_string()));
        self
    }
    /// Encode the request as JSON and defer any encoding error until send time.
    pub fn json(mut self, value: &impl Serialize) -> Self {
        let bytes = serde_json::to_vec(value);
        if self.path.ends_with("/respond")
            && let Ok(b) = &bytes
        {
            self.timeout_ms += (b.len() as u64 / 10000) * 1000;
        }
        self.body = Some(bytes);
        self.content_type("application/json")
    }
    fn content_type(mut self, mime: &str) -> Self {
        self.headers.retain(|(k, _)| k != "content-type");
        self.headers.push(("content-type".into(), mime.into()));
        self
    }
    /// Raw import archive, compressed hook or image. Use limits for server-specific caps.
    pub fn upload(mut self, bytes: Vec<u8>, mime: &str) -> Self {
        self.body = Some(Ok(bytes));
        if mime == "application/wasm" {
            self.headers
                .push(("content-encoding".into(), "gzip".into()));
        }
        if mime == "application/gzip" {
            self.upload = 16 << 20;
        }
        self.content_type(mime)
    }
    /// Limit uploads and downloads in bytes, subject to the proxy response cap.
    pub fn limits(mut self, upload: u64, download: u64) -> Self {
        self.upload = upload;
        self.limits.max_bytes = download.min(protocol::MAX_PROXIED_BODY_BYTES);
        self
    }
    /// Set both the response header deadline and the idle interval between chunks.
    pub fn timeout(mut self, wait: Duration) -> Self {
        self.timeout_ms = wait.as_millis() as u64;
        self.limits.idle_ms = self.timeout_ms;
        self
    }
    /// Send the request and decode its body. See [Self::response] for metadata.
    ///
    /// # Errors
    /// Propagates the same failures as [Self::response].
    pub async fn send(self, api: &Api) -> Result<T> {
        Ok(self.response(api).await?.body)
    }
    /// Send once and replay at most once after session renewal.
    ///
    /// # Errors
    /// Reports invalid requests, transfer failures, server errors and decoding failures.
    pub async fn response(mut self, api: &Api) -> Result<Response<T>> {
        if !self.valid || protocol::traverses(&self.path) {
            return Err(Error::Invalid("bad route segment"));
        }
        let generation = api.generation().await;
        let needs_body = self.renew && self.body.is_some();
        let request = api.prepare(&mut self)?;
        // The body is always buffered. Cloning the prepared request shares its
        // bytes and leaves cookie selection to the client on each attempt.
        let replay = if needs_body {
            Some(
                request
                    .try_clone()
                    .ok_or(Error::Invalid("cannot encode request"))?,
            )
        } else {
            None
        };
        let bytes = match api.once(&self, request).await {
            Err(Error::Expired) => {
                api.renew(generation).await?;
                let request = match replay {
                    Some(request) => request,
                    None => api.prepare(&mut self)?,
                };
                api.once(&self, request).await?
            }
            r => r?,
        };
        let Response {
            body,
            status,
            content_type,
            disposition,
            notes,
        } = bytes;
        Ok(Response {
            body: (self.decode)(body)?,
            status,
            content_type,
            disposition,
            notes,
        })
    }
}
impl Request<()> {
    /// The permission and elicitation handlers acknowledge a decision with
    /// plain OK. Keep JSON decoding strict on routes that return data.
    pub fn acknowledgement(mut self) -> Self {
        self.decode = |body| match body.as_slice() {
            b"" | b"OK" => Ok(()),
            _ => Ok(serde_json::from_slice(&body)?),
        };
        self
    }
}

#[test]
fn a_missing_route_argument_marks_the_request_invalid() {
    assert!(!Request::<()>::new(http::Method::GET, "/tasks/{id}", &[]).valid);
}

#[test]
fn accepts_plain_acknowledgement_only_on_opted_in_unit_routes() {
    let request = || Request::<()>::new(http::Method::POST, "/review", &[]);
    assert!((request().decode)(b"OK".to_vec()).is_err());
    let decode = request().acknowledgement().decode;
    for value in ["OK", "", "null"] {
        assert!(decode(value.as_bytes().to_vec()).is_ok());
    }
    assert!(decode(b"Unexpected response".to_vec()).is_err());
}

impl Request<Vec<u8>> {
    pub(crate) fn binary(mut self) -> Self {
        self.decode = Ok;
        self
    }
}

impl crate::routes::AuthenticatedUser {
    /// Check individual files before encoding, and the actual JSON against
    /// the request budget. Older servers omit both limits.
    pub fn attachments<T>(&self, mut request: Request<T>, sizes: &[u64]) -> Result<Request<T>> {
        let limits = self.attachment_limits.as_ref();
        let file = limits.and_then(|l| l.file_bytes).unwrap_or(3 << 20).max(0) as u64;
        let total = limits
            .and_then(|l| l.request_bytes)
            .unwrap_or(4 << 20)
            .max(0) as u64;
        if sizes.iter().any(|&size| size > file) {
            return Err(Error::TooLarge);
        }
        request.upload = total;
        Ok(request)
    }
}

#[test]
fn account_scope_does_not_retarget_open_requests() {
    let base = Api::new("http://localhost:3100").unwrap();
    let account = base.clone().for_account(Some("active"));
    let explicit = [("x-agentrq-page-account".to_string(), "previous".to_string())];
    assert_eq!(account.headers(&explicit), explicit);
    assert_eq!(account.headers(&[])[0].1, "active");
    assert!(base.clone().for_account(Some("")).headers(&[]).is_empty());
    assert!(base.headers(&[]).is_empty());
}

#[test]
fn account_refusal_is_bound_to_the_page_and_requires_the_server_marker() {
    let api = Api::new("http://localhost").unwrap();
    api.note_refusal(409, None);
    api.note_refusal(409, Some("account_not_allowed"));
    assert_eq!(api.account_refusal(), None);
    api.clone().note_refusal(403, Some("account_not_allowed"));
    assert_eq!(api.account_refusal(), Some(AccountRefusal::NotAllowed));
    let next = api.clone().for_account(None);
    assert_eq!(next.account_refusal(), None);
    next.note_refusal(409, Some("another_account"));
    assert_eq!(next.account_refusal(), Some(AccountRefusal::AnotherAccount));
}

#[test]
fn page_notices_require_an_explicit_marker_and_stay_in_their_account() {
    use serde_json::json;
    let api = Api::new("http://localhost").unwrap();
    let receiver = api.page_notices();
    let next = api.clone().for_account(Some("new"));
    let details = json!({"error":{"reason":"maintenance","page":"/billing","message":"Closed"},"maintenance":{"message":"Updating"}});
    api.note_page(503, false, &Value::Null);
    api.note_page(403, false, &details);
    api.note_page(403, true, &json!({"error":{"page":"//foreign"}}));
    next.note_page(503, false, &details);
    assert!(receiver.borrow().is_none());
    api.clone().note_page(503, false, &details);
    assert_eq!(
        *receiver.borrow(),
        Some(PageNotice::Maintenance(details["maintenance"].clone()))
    );
    api.note_page(403, true, &details);
    assert_eq!(
        *receiver.borrow(),
        Some(PageNotice::Closed {
            page: "/billing".into(),
            message: "Closed".into()
        })
    );
}
