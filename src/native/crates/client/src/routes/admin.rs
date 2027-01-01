// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Administration, configuration and mailings.

use super::Hook;
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(AdminAuthConfig {
    oidc: AdminOIDCButton = "oidc",
    closed: bool = "closed",
});
record!(AdminOIDCButton {
    name: String = "name",
    icon: String = "icon",
});
record!(LoginResult {
    token: String = "token",
    status: String = "status",
});
record!(AdminSignIn {
    root_token: String = "rootToken",
});
record!(AdminSession {
    id: String = "id",
    role: String = "role",
    addons: Vec<String> = "addons",
});
record!(ListAppAdminsResponse {
    admins: Vec<AppAdmin> = "admins",
});
record!(AppAdmin {
    id: String = "id",
    email: String = "email",
    last_signed_in_at: String = "lastSignedInAt",
    created_at: String = "createdAt",
    deleted_at: String = "deletedAt",
});
record!(CreateAppAdminRequest {
    email: String = "email",
});
record!(AdminOIDC {
    enabled: bool = "enabled",
    name: String = "name",
    issuer: String = "issuer",
    client_id: String = "clientId",
    has_client_secret: bool = "hasClientSecret",
    scopes: String = "scopes",
    icon: String = "icon",
    callback_urls: Vec<String> = "callbackUrls",
});
record!(UpdateAdminOIDCRequest {
    enabled: bool = "enabled",
    name: String = "name",
    issuer: String = "issuer",
    client_id: String = "clientId",
    client_secret: String = "clientSecret",
    scopes: String = "scopes",
    icon: String = "icon",
});
record!(MaintenanceStatus {
    phase: String = "phase",
    message: String = "message",
    ends_at: String = "endsAt",
    started_at: String = "startedAt",
    on_at: String = "onAt",
    quiet: bool = "quiet",
    unguarded: Vec<String> = "unguarded",
    waiting_for: String = "waitingFor",
    problem: String = "problem",
    servers: Vec<MaintenanceServer> = "servers",
    open_tables: Vec<String> = "openTables",
});
record!(MaintenanceServer {
    name: String = "name",
    drained: bool = "drained",
});
record!(MaintenanceChange {
    message: String = "message",
    ends_at: String = "endsAt",
});
record!(ListHooksResponse {
    hooks: Vec<Hook> = "hooks",
});
record!(SetHookEnabledRequest {
    enabled: bool = "enabled",
});
record!(ListAppConfigurationsResponse {
    configurations: Vec<AppConfiguration> = "configurations",
});
record!(AppConfiguration {
    key: String = "key",
    value: Value = "value",
    revision: String = "revision",
    secrets_renewed: Vec<String> = "secretsRenewed",
    unused_accounts: i64 = "unusedAccounts",
    published_encryption_key: bool = "publishedEncryptionKey",
    env: Value = "env",
    app_url: String = "appUrl",
    sign_in_urls: Vec<String> = "signInUrls",
    default_base_url: String = "defaultBaseUrl",
    waits_for_restart: Vec<String> = "waitsForRestart",
    addon: AppConfigurationAddOn = "addon",
});
record!(AppConfigurationAddOn {
    name: String = "name",
    license: String = "license",
    license_url: String = "licenseUrl",
    license_email: String = "licenseEmail",
    license_subject: String = "licenseSubject",
    license_field: String = "licenseField",
    server_licensed: bool = "serverLicensed",
    enabled_env: String = "enabledEnv",
    off_reason: String = "offReason",
});
record!(EditConfiguration {
    configuration: AppConfiguration = "configuration",
    revision: i64 = "revision",
});
record!(UpdateAppConfigurationRequest {
    value: Value = "value",
    revision: String = "revision",
    reason: String = "reason",
});
record!(ListAppConfigurationHistoriesResponse {
    current_version: i64 = "currentVersion",
    histories: Vec<AppConfigurationHistory> = "histories",
});
record!(AppConfigurationHistory {
    version: i64 = "version",
    overridden_at: String = "overriddenAt",
    overridden_by: String = "overriddenBy",
    override_reason: String = "overrideReason",
});
record!(RollbackAppConfigurationRequest {
    reason: String = "reason",
});
record!(AdminMailStatus {
    set_up: bool = "setUp",
    failing_since: String = "failingSince",
    last_failed_at: String = "lastFailedAt",
    reason: String = "reason",
    test_address: String = "testAddress",
});
record!(SendTestEmailResponse {
    sent_to: String = "sentTo",
});
record!(SendTestEmailRequest { to: String = "to" });
record!(AdminMailings {
    set_up: bool = "setUp",
    test_address: String = "testAddress",
    recipients: i64 = "recipients",
    news_recipients: i64 = "newsRecipients",
    per_minute: i64 = "perMinute",
    mailings: Vec<AdminMailing> = "mailings",
});
record!(AdminMailing {
    id: String = "id",
    kind: String = "kind",
    subject: String = "subject",
    started_at: String = "startedAt",
    stopped_at: String = "stoppedAt",
    recipients: i64 = "recipients",
    sent: i64 = "sent",
    open: i64 = "open",
    sending: i64 = "sending",
    failed: i64 = "failed",
    unsure: i64 = "unsure",
});
record!(AdminMailingPreview {
    subject: String = "subject",
    text: String = "text",
    html: String = "html",
});
record!(AdminMailingText {
    kind: String = "kind",
    subject: String = "subject",
    body: String = "body",
});
record!(AdminMailingTested {
    id: String = "id",
    sent_to: String = "sentTo",
    recipients: i64 = "recipients",
});
record!(AdminMailingTestRequest { to: String = "to" });
record!(AdminMailingRate {
    per_minute: i64 = "perMinute",
});
record!(AdminCluster {
    this: AdminClusterSelf = "self",
    now: String = "now",
    instances: Vec<AdminClusterInstance> = "instances",
    settings: AdminClusterSettings = "settings",
});
record!(AdminClusterSelf {
    instance_id: String = "instanceId",
    upstream_addr: String = "upstreamAddr",
    internal_addr: String = "internalAddr",
    started_at: String = "startedAt",
    node: AdminClusterNode = "node",
});
record!(AdminClusterNode {
    number: i64 = "number",
    holder: String = "holder",
    pinned: bool = "pinned",
});
record!(AdminClusterInstance {
    id: String = "id",
    upstream_addr: String = "upstreamAddr",
    started_at: String = "startedAt",
    last_seen: String = "lastSeen",
    draining: bool = "draining",
    this: bool = "self",
});
record!(AdminClusterSettings {
    secret_set: bool = "secretSet",
    secret_previous_set: bool = "secretPreviousSet",
    trusted_proxies: Vec<String> = "trustedProxies",
    stores: Vec<AdminClusterStore> = "stores",
});
record!(AdminClusterStore {
    name: String = "name",
    storage: String = "storage",
});
record!(LicenseStatus {
    edition: String = "edition",
    setup_required: bool = "setupRequired",
    status: String = "status",
    reason: String = "reason",
    locked: bool = "locked",
    locks_at: String = "locksAt",
    key: LicenseKey = "key",
    accounts: i64 = "accounts",
});
record!(LicenseKey {
    r#type: String = "type",
    server_name: String = "serverName",
    subject: String = "subject",
    addons: Vec<String> = "addons",
    max_users: i64 = "maxUsers",
    max_running_agents_per_user: i64 = "maxRunningAgentsPerUser",
    expires_at: String = "expiresAt",
});
record!(UploadLoginIconResponse {
    url: String = "url",
});

/// GET /auth/admin/config
pub fn get_auth_admin_config() -> Request<AdminAuthConfig> {
    Request::new(Method::GET, "/auth/admin/config", &[])
}
/// POST /auth/admin/login
pub fn post_auth_admin_login(body: &AdminSignIn) -> Request<LoginResult> {
    Request::new(Method::POST, "/auth/admin/login", &[]).json(body)
}
/// POST /auth/admin/logout
pub fn post_auth_admin_logout() -> Request<LoginResult> {
    Request::new(Method::POST, "/auth/admin/logout", &[])
}
/// GET /admin/v1/session
pub fn get_admin_v1_session() -> Request<AdminSession> {
    Request::new(Method::GET, "/admin/v1/session", &[])
}
/// GET /admin/v1/admins
pub fn get_admin_v1_admins() -> Request<ListAppAdminsResponse> {
    Request::new(Method::GET, "/admin/v1/admins", &[])
}
/// POST /admin/v1/admins
pub fn post_admin_v1_admins(body: &CreateAppAdminRequest) -> Request<AppAdmin> {
    Request::new(Method::POST, "/admin/v1/admins", &[]).json(body)
}
/// DELETE /admin/v1/admins/{id}
pub fn delete_admin_v1_admins_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/admins/{id}", &[id])
}
/// GET /admin/v1/oidc
pub fn get_admin_v1_oidc() -> Request<AdminOIDC> {
    Request::new(Method::GET, "/admin/v1/oidc", &[])
}
/// PUT /admin/v1/oidc
pub fn put_admin_v1_oidc(body: &UpdateAdminOIDCRequest) -> Request<AdminOIDC> {
    Request::new(Method::PUT, "/admin/v1/oidc", &[]).json(body)
}
/// GET /admin/v1/maintenance
pub fn get_admin_v1_maintenance() -> Request<MaintenanceStatus> {
    Request::new(Method::GET, "/admin/v1/maintenance", &[])
}
/// PUT /admin/v1/maintenance
pub fn put_admin_v1_maintenance(body: &MaintenanceChange) -> Request<MaintenanceStatus> {
    Request::new(Method::PUT, "/admin/v1/maintenance", &[]).json(body)
}
/// POST /admin/v1/maintenance/start
pub fn post_admin_v1_maintenance_start(body: &MaintenanceChange) -> Request<MaintenanceStatus> {
    Request::new(Method::POST, "/admin/v1/maintenance/start", &[]).json(body)
}
/// POST /admin/v1/maintenance/end
pub fn post_admin_v1_maintenance_end() -> Request<MaintenanceStatus> {
    Request::new(Method::POST, "/admin/v1/maintenance/end", &[])
}
/// GET /admin/v1/hooks
pub fn get_admin_v1_hooks() -> Request<ListHooksResponse> {
    Request::new(Method::GET, "/admin/v1/hooks", &[])
}
/// POST /admin/v1/hooks
pub fn post_admin_v1_hooks(bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::POST, "/admin/v1/hooks", &[]).upload(bytes, "application/wasm")
}
/// PUT /admin/v1/hooks/{id}
pub fn put_admin_v1_hooks_id(id: &str, bytes: Vec<u8>) -> Request<Hook> {
    Request::new(Method::PUT, "/admin/v1/hooks/{id}", &[id]).upload(bytes, "application/wasm")
}
/// PATCH /admin/v1/hooks/{id}
pub fn patch_admin_v1_hooks_id(id: &str, body: &SetHookEnabledRequest) -> Request<Hook> {
    Request::new(Method::PATCH, "/admin/v1/hooks/{id}", &[id]).json(body)
}
/// DELETE /admin/v1/hooks/{id}
pub fn delete_admin_v1_hooks_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/hooks/{id}", &[id])
}
/// GET /admin/v1/configurations
pub fn get_admin_v1_configurations() -> Request<ListAppConfigurationsResponse> {
    Request::new(Method::GET, "/admin/v1/configurations", &[])
}
/// PUT /admin/v1/configurations/{key}
pub fn put_admin_v1_configurations_key(
    key: &str,
    body: &UpdateAppConfigurationRequest,
) -> Request<EditConfiguration> {
    Request::new(Method::PUT, "/admin/v1/configurations/{key}", &[key]).json(body)
}
/// GET /admin/v1/configuration-histories
pub fn get_admin_v1_configuration_histories() -> Request<ListAppConfigurationHistoriesResponse> {
    Request::new(Method::GET, "/admin/v1/configuration-histories", &[])
}
/// POST /admin/v1/configuration-histories/{version}/rollback
pub fn post_admin_v1_configuration_histories_version_rollback(
    version: &str,
    body: &RollbackAppConfigurationRequest,
) -> Request<EditConfiguration> {
    Request::new(
        Method::POST,
        "/admin/v1/configuration-histories/{version}/rollback",
        &[version],
    )
    .json(body)
}
/// GET /admin/v1/email
pub fn get_admin_v1_email() -> Request<AdminMailStatus> {
    Request::new(Method::GET, "/admin/v1/email", &[])
}
/// POST /admin/v1/email/test
pub fn post_admin_v1_email_test(body: &SendTestEmailRequest) -> Request<SendTestEmailResponse> {
    Request::new(Method::POST, "/admin/v1/email/test", &[]).json(body)
}
/// GET /admin/v1/email/mailings
pub fn get_admin_v1_email_mailings() -> Request<AdminMailings> {
    Request::new(Method::GET, "/admin/v1/email/mailings", &[])
}
/// POST /admin/v1/email/mailings/preview
pub fn post_admin_v1_email_mailings_preview(
    body: &AdminMailingText,
) -> Request<AdminMailingPreview> {
    Request::new(Method::POST, "/admin/v1/email/mailings/preview", &[]).json(body)
}
/// POST /admin/v1/email/mailings/test
pub fn post_admin_v1_email_mailings_test(
    body: &AdminMailingTestRequest,
) -> Request<AdminMailingTested> {
    Request::new(Method::POST, "/admin/v1/email/mailings/test", &[]).json(body)
}
/// POST /admin/v1/email/mailings/{id}/send
pub fn post_admin_v1_email_mailings_id_send(id: &str) -> Request<AdminMailing> {
    Request::new(Method::POST, "/admin/v1/email/mailings/{id}/send", &[id])
}
/// POST /admin/v1/email/mailings/{id}/stop
pub fn post_admin_v1_email_mailings_id_stop(id: &str) -> Request<AdminMailing> {
    Request::new(Method::POST, "/admin/v1/email/mailings/{id}/stop", &[id])
}
/// PUT /admin/v1/email/mailings/rate
pub fn put_admin_v1_email_mailings_rate(body: &AdminMailingRate) -> Request<AdminMailings> {
    Request::new(Method::PUT, "/admin/v1/email/mailings/rate", &[]).json(body)
}
/// GET /admin/v1/cluster
pub fn get_admin_v1_cluster() -> Request<AdminCluster> {
    Request::new(Method::GET, "/admin/v1/cluster", &[])
}
/// GET /admin/v1/license
pub fn get_admin_v1_license() -> Request<LicenseStatus> {
    Request::new(Method::GET, "/admin/v1/license", &[])
}
/// POST /admin/v1/login-icons
pub fn post_admin_v1_login_icons(bytes: Vec<u8>) -> Request<UploadLoginIconResponse> {
    Request::new(Method::POST, "/admin/v1/login-icons", &[])
        .upload(bytes, "application/octet-stream")
}
