// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Administration, configuration and mailings.

use super::Hook;
use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(AdminAuthConfig {
    oidc: AdminOIDCButton,
    closed: bool,
});
record!(AdminOIDCButton {
    name: String,
    icon: String,
});
record!(LoginResult {
    token: String,
    status: String,
});
record!(AdminSignIn { root_token: String });
record!(AdminSession {
    id: String,
    role: String,
    addons: Vec<String>,
});
record!(ListAppAdminsResponse {
    admins: Vec<AppAdmin>,
});
record!(AppAdmin {
    id: String,
    email: String,
    last_signed_in_at: String,
    created_at: String,
    deleted_at: String,
});
record!(CreateAppAdminRequest { email: String });
record!(AdminOIDC {
    enabled: bool,
    name: String,
    issuer: String,
    client_id: String,
    has_client_secret: bool,
    scopes: String,
    icon: String,
    callback_urls: Vec<String>,
});
record!(UpdateAdminOIDCRequest {
    enabled: bool,
    name: String,
    issuer: String,
    client_id: String,
    client_secret: String,
    scopes: String,
    icon: String,
});
record!(MaintenanceStatus {
    phase: String,
    message: String,
    ends_at: String,
    started_at: String,
    on_at: String,
    quiet: bool,
    unguarded: Vec<String>,
    waiting_for: String,
    problem: String,
    servers: Vec<MaintenanceServer>,
    open_tables: Vec<String>,
});
record!(MaintenanceServer {
    name: String,
    drained: bool,
});
record!(MaintenanceChange {
    message: String,
    ends_at: String,
});
record!(ListHooksResponse {
    hooks: Vec<Hook>,
});
record!(SetHookEnabledRequest { enabled: bool });
record!(ListAppConfigurationsResponse {
    configurations: Vec<AppConfiguration>,
});
record!(AppConfiguration {
    key: String,
    value: Value,
    revision: String,
    secrets_renewed: Vec<String>,
    unused_accounts: i64,
    published_encryption_key: bool,
    env: Value,
    app_url: String,
    sign_in_urls: Vec<String>,
    default_base_url: String,
    waits_for_restart: Vec<String>,
    addon: AppConfigurationAddOn,
});
record!(AppConfigurationAddOn {
    name: String,
    license: String,
    license_url: String,
    license_email: String,
    license_subject: String,
    license_field: String,
    server_licensed: bool,
    enabled_env: String,
    off_reason: String,
});
record!(EditConfiguration {
    configuration: AppConfiguration,
    revision: i64,
});
record!(UpdateAppConfigurationRequest {
    value: Value,
    revision: String,
    reason: String,
});
record!(ListAppConfigurationHistoriesResponse {
    current_version: i64,
    histories: Vec<AppConfigurationHistory>,
});
record!(AppConfigurationHistory {
    version: i64,
    overridden_at: String,
    overridden_by: String,
    override_reason: String,
});
record!(RollbackAppConfigurationRequest { reason: String });
record!(AdminMailStatus {
    set_up: bool,
    failing_since: String,
    last_failed_at: String,
    reason: String,
    test_address: String,
});
record!(SendTestEmailResponse { sent_to: String });
record!(SendTestEmailRequest { to: String });
record!(AdminMailings {
    set_up: bool,
    test_address: String,
    recipients: i64,
    news_recipients: i64,
    news_to_all: bool,
    news_lacks: String,
    per_minute: i64,
    mailings: Vec<AdminMailing>,
});
record!(AdminMailing {
    id: String,
    kind: String,
    subject: String,
    started_at: String,
    stopped_at: String,
    recipients: i64,
    sent: i64,
    open: i64,
    sending: i64,
    failed: i64,
    unsure: i64,
});
record!(AdminMailingPreview {
    name: String,
    without_name: Box<AdminMailingPreview>,
    subject: String,
    text: String,
    html: String,
});
record!(AdminMailingText {
    kind: String,
    subject: String,
    body: String,
});
record!(AdminMailingTested {
    without_name: i64,
    id: String,
    sent_to: String,
    recipients: i64,
});
record!(AdminMailingTestRequest { to: String });
record!(AdminMailingRate { per_minute: i64 });
record!(AdminCluster {
    this: AdminClusterSelf = "self",
    now: String,
    instances: Vec<AdminClusterInstance>,
    settings: AdminClusterSettings,
});
record!(AdminClusterSelf {
    instance_id: String,
    upstream_addr: String,
    internal_addr: String,
    started_at: String,
    node: AdminClusterNode,
});
record!(AdminClusterNode {
    number: i64,
    holder: String,
    pinned: bool,
});
record!(AdminClusterInstance {
    id: String,
    upstream_addr: String,
    started_at: String,
    last_seen: String,
    draining: bool,
    this: bool = "self",
});
record!(AdminClusterSettings {
    secret_set: bool,
    secret_previous_set: bool,
    trusted_proxies: Vec<String>,
    stores: Vec<AdminClusterStore>,
});
record!(AdminClusterStore {
    name: String,
    storage: String,
});
record!(LicenseStatus {
    edition: String,
    setup_required: bool,
    status: String,
    reason: String,
    locked: bool,
    locks_at: String,
    key: LicenseKey,
    accounts: i64,
});
record!(LicenseKey {
    r#type: String,
    server_name: String,
    subject: String,
    addons: Vec<String>,
    max_users: i64,
    max_running_agents_per_user: i64,
    expires_at: String,
});
record!(UploadLoginIconResponse { url: String });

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

#[test]
fn mailing_personalization_is_optional() {
    use serde_json::{from_value, json};
    let preview: AdminMailingPreview = from_value(json!({
        "name":"Sam","subject":"Hi Sam","withoutName":{"subject":"Hi"}
    }))
    .unwrap();
    assert_eq!(preview.name.as_deref(), Some("Sam"));
    let fallback = preview.without_name.unwrap();
    assert_eq!(fallback.subject.as_deref(), Some("Hi"));
    assert!(fallback.without_name.is_none());
    for count in [None, Some(0), Some(3)] {
        let data = count.map_or(json!({}), |n| json!({"withoutName": n}));
        let tested: AdminMailingTested = from_value(data.clone()).unwrap();
        assert_eq!(tested.without_name, count);
        assert_eq!(serde_json::to_value(tested).unwrap(), data);
    }
}
