// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Limits, plans, subscriptions and payments.

use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(LimitEntry {
    deletes_from: String,
    kind: String,
    value: String,
});
record!(LimitCategory {
    title: String,
    help: String,
});
record!(LimitKind {
    key: String,
    label: String,
    help: String,
    unit: String,
    category: LimitCategory,
    least: i64,
    deletes: bool,
});
record!(LimitPlan {
    id: i64,
    name: String,
    agents_included: i64,
    limits: Vec<LimitEntry>,
});
record!(LimitDefaultsResponse {
    defaults: Vec<LimitEntry>,
    kinds: Vec<LimitKind>,
    plans: Vec<LimitPlan>,
    plans_away: bool,
});
record!(Plan {
    id: i64,
    name: String,
    description: String,
    state: String,
    position: i64,
    trial_days: i64,
    agents_included: i64,
    agents_most: i64,
    seat_month: i64,
    seat_year: i64,
    agent_month: i64,
    agent_year: i64,
    revision: i64,
    warned: i64,
    organizations: i64,
    missing: bool,
});
record!(LimitSaveDefaultsRequest {
    changes: Vec<LimitChange>,
});
record!(LimitChange {
    kind: String,
    value: String,
    was: String,
});
record!(LimitPreviewResponse {
    shorter: bool,
    days: i64,
    tasks: i64,
    all: bool,
    plans_away: bool,
});
record!(LimitPlanLimitsResponse {
    limits: Vec<LimitEntry>,
    kinds: Vec<LimitKind>,
});
record!(LimitImpactResponse {
    organizations: i64,
    over: Value,
    all: bool,
});
record!(PlansResponse {
    plans: Vec<Plan>,
    lacks: String,
    undecided: i64,
    reopened: i64,
    waiting: i64,
    unknown_price: i64,
    canceled: i64,
    deletes: bool,
    free_ends_at: String,
    free_ending: i64,
    free_ends_for_all: bool,
});
record!(DecideResponse { decided: i64 });
record!(DecideRequest {
    free: bool,
    selling: bool,
});
record!(CanceledResponse {
    organizations: Vec<CanceledOrganization>,
    count: i64,
    deletes: bool,
});
record!(CanceledOrganization {
    id: String,
    name: String,
    admins: Vec<String>,
    ended_at: String,
    deletes_at: String,
    would_delete_at: String,
    confirmed: bool,
    deleted_at: String,
});
record!(ContentsResponse {
    workspaces: i64,
    tasks: i64,
    files: i64,
    others: i64,
});
record!(FreePlanResponse {
    organizations: i64,
    kept: i64,
    endings: Vec<FreeEnding>,
    ended: Vec<FreeEnding>,
    deleted: i64,
    mail: bool,
    selling: bool,
});
record!(FreeEnding {
    ends_at: String,
    deletes_at: String,
    organizations: i64,
    untold: i64,
});
record!(EndFreeResponse { changed: i64 });
record!(EndFreeRequest {
    ends_at: String,
    deletes_at: String,
    organization_id: String,
    was: String,
    was_deletes: String,
});
record!(DeleteFreeRequest {
    deletes_at: String,
    was: String,
});
record!(KeepFreeRequest {
    organization_id: String,
    keep: bool,
});
record!(FreeListResponse {
    organizations: Vec<FreeOrganization>,
    count: i64,
});
record!(FreeOrganization {
    id: String,
    name: String,
    admins: Vec<String>,
    status: String,
    kept: bool,
    ends_at: String,
    deletes_at: String,
    deleted_at: String,
});
record!(FindResponse {
    organizations: Vec<FreeOrganization>,
});
record!(FindRequest { email: String });
record!(Billing {
    status: String,
    organization_id: String,
    plan: Offer,
    period: String,
    seats: i64,
    extra_agents: i64,
    people: i64,
    invited: i64,
    seats_most: i64,
    trial_used: bool,
    trial_elsewhere: bool,
    can_subscribe: bool,
    has_customer: bool,
    billed: bool,
    paid_until: String,
    ends_at: String,
    ended_at: String,
    deletes_at: String,
    deleted_at: String,
    free_ends_at: String,
    pending_until: String,
    changing: bool,
    seats_unknown: bool,
    ordered: i64,
    closed: bool,
    unknown_price: bool,
    seat_amount: i64,
    agent_amount: i64,
    adds_tax: bool,
    promotion_codes: bool,
    terms: Terms,
    refunds: String,
    renewals: Value,
    next: Next,
    offers: Vec<Offer>,
    british: bool,
    active_agents: i64,
});
record!(Offer {
    id: i64,
    name: String,
    description: String,
    trial_days: i64,
    agents_included: i64,
    agents_most: i64,
    seat_month: i64,
    seat_year: i64,
    agent_month: i64,
    agent_year: i64,
    limits: Value,
    promises: Value,
});
record!(Terms {
    url: String,
    version: String,
});
record!(Next {
    from: String,
    price_id: String,
    plan: Offer,
    period: String,
    seats: i64,
    extra_agents: i64,
});
record!(Page { url: String });
record!(Order {
    plan_id: i64,
    period: String,
    seats: i64,
    seat_amount: i64,
    agent_amount: i64,
    trial_days: i64,
    plan_name: String,
    adds_tax: bool,
    terms: Terms,
    refunds: String,
    agrees_to_renew: bool,
    renewal: String,
    knows_deleted: bool,
    reminders_shown: String,
});
record!(Payment {
    amount: i64,
    taxed: bool,
    currency: String,
    on_its_way: bool,
    discounted: bool,
});
record!(Quote {
    at_once: bool,
    due: i64,
    due_taxed: bool,
    due_total: i64,
    at: String,
    recurring: i64,
    recurring_taxed: bool,
    recurring_total: i64,
    from: String,
    seats: i64,
    people: i64,
    invited: i64,
    agent_amount: i64,
    revision: i64,
    discounted: bool,
});
record!(Change {
    plan_id: i64,
    period: String,
    seats: i64,
    extra_agents: i64,
    quote: Quote,
});
record!(Changed { pay_url: String });
record!(Waiting {
    pending_until: String,
    from: String,
    price_id: String,
    seats: i64,
    extra_agents: i64,
});
record!(Founded {
    subscriptions: Vec<FoundedSubscription>,
});
record!(FoundedSubscription {
    organization_id: String,
    name: String,
    standing: String,
    trial: bool,
    until: String,
    waits: bool,
    data_days: i64,
});
record!(CanceledFounded { until: String });
record!(CancelFounded { until: String });

/// GET /admin/v1/addons/limits/defaults
pub fn get_admin_v1_addons_limits_defaults() -> Request<LimitDefaultsResponse> {
    Request::new(Method::GET, "/admin/v1/addons/limits/defaults", &[])
}
/// PUT /admin/v1/addons/limits/defaults
pub fn put_admin_v1_addons_limits_defaults(
    body: &LimitSaveDefaultsRequest,
) -> Request<LimitDefaultsResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/limits/defaults", &[]).json(body)
}
/// GET /admin/v1/addons/limits/defaults/{kind}/preview
pub fn get_admin_v1_addons_limits_defaults_kind_preview(
    kind: &str,
) -> Request<LimitPreviewResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/defaults/{kind}/preview",
        &[kind],
    )
}
/// PUT /admin/v1/addons/limits/plans/{plan}
pub fn put_admin_v1_addons_limits_plans_plan(
    plan: &str,
    body: &LimitSaveDefaultsRequest,
) -> Request<LimitPlanLimitsResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/limits/plans/{plan}", &[plan]).json(body)
}
/// GET /admin/v1/addons/limits/plans/{plan}/{kind}/preview
pub fn get_admin_v1_addons_limits_plans_plan_kind_preview(
    plan: &str,
    kind: &str,
) -> Request<LimitPreviewResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/plans/{plan}/{kind}/preview",
        &[plan, kind],
    )
}
/// GET /admin/v1/addons/limits/plans/{plan}/impact
pub fn get_admin_v1_addons_limits_plans_plan_impact(plan: &str) -> Request<LimitImpactResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/limits/plans/{plan}/impact",
        &[plan],
    )
}
/// GET /admin/v1/addons/stripe/plans
pub fn get_admin_v1_addons_stripe_plans() -> Request<PlansResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/plans", &[])
}
/// POST /admin/v1/addons/stripe/plans
pub fn post_admin_v1_addons_stripe_plans(body: &Plan) -> Request<Plan> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/plans", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/plans/{id}
pub fn put_admin_v1_addons_stripe_plans_id(id: &str, body: &Plan) -> Request<Plan> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/plans/{id}", &[id]).json(body)
}
/// DELETE /admin/v1/addons/stripe/plans/{id}
pub fn delete_admin_v1_addons_stripe_plans_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/admin/v1/addons/stripe/plans/{id}", &[id])
}
/// POST /admin/v1/addons/stripe/undecided
pub fn post_admin_v1_addons_stripe_undecided(body: &DecideRequest) -> Request<DecideResponse> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/undecided", &[]).json(body)
}
/// GET /admin/v1/addons/stripe/canceled
pub fn get_admin_v1_addons_stripe_canceled() -> Request<CanceledResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/canceled", &[])
}
/// GET /admin/v1/addons/stripe/canceled/{id}/contents
pub fn get_admin_v1_addons_stripe_canceled_id_contents(id: &str) -> Request<ContentsResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/stripe/canceled/{id}/contents",
        &[id],
    )
}
/// GET /admin/v1/addons/stripe/free
pub fn get_admin_v1_addons_stripe_free() -> Request<FreePlanResponse> {
    Request::new(Method::GET, "/admin/v1/addons/stripe/free", &[])
}
/// PUT /admin/v1/addons/stripe/free
pub fn put_admin_v1_addons_stripe_free(body: &EndFreeRequest) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/free/deletion
pub fn put_admin_v1_addons_stripe_free_deletion(
    body: &DeleteFreeRequest,
) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free/deletion", &[]).json(body)
}
/// PUT /admin/v1/addons/stripe/free/keep
pub fn put_admin_v1_addons_stripe_free_keep(body: &KeepFreeRequest) -> Request<EndFreeResponse> {
    Request::new(Method::PUT, "/admin/v1/addons/stripe/free/keep", &[]).json(body)
}
/// GET /admin/v1/addons/stripe/free/organizations
pub fn get_admin_v1_addons_stripe_free_organizations() -> Request<FreeListResponse> {
    Request::new(
        Method::GET,
        "/admin/v1/addons/stripe/free/organizations",
        &[],
    )
}
/// POST /admin/v1/addons/stripe/free/find
pub fn post_admin_v1_addons_stripe_free_find(body: &FindRequest) -> Request<FindResponse> {
    Request::new(Method::POST, "/admin/v1/addons/stripe/free/find", &[]).json(body)
}
record!(TeamEmailsReply { offered: bool });

/// GET /api/v1/public/addons/stripe/emails — teamEmailsOffered
pub fn get_public_addons_stripe_emails() -> Request<TeamEmailsReply> {
    Request::new(Method::GET, "/api/v1/public/addons/stripe/emails", &[]).without_refresh()
}

/// Read the current plan without initiating a refresh.
/// GET /api/v1/billing — fetchBilling
pub fn get_billing() -> Request<Billing> {
    Request::new(Method::GET, "/api/v1/billing", &[])
}
/// POST /api/v1/billing/refresh — refreshBilling
pub fn post_billing_refresh() -> Request<Billing> {
    Request::new(Method::POST, "/api/v1/billing/refresh", &[])
}
/// POST /api/v1/billing/checkout — openCheckout
pub fn post_billing_checkout(body: &Order) -> Request<Page> {
    Request::new(Method::POST, "/api/v1/billing/checkout", &[]).json(body)
}
/// POST /api/v1/billing/portal — openPortal
pub fn post_billing_portal() -> Request<Page> {
    Request::new(Method::POST, "/api/v1/billing/portal", &[])
}
/// GET /api/v1/billing/payment — fetchNextPayment
pub fn get_billing_payment() -> Request<Payment> {
    Request::new(Method::GET, "/api/v1/billing/payment", &[])
}
/// POST /api/v1/billing/quote — quoteChange
pub fn post_billing_quote(body: &Change) -> Request<Quote> {
    Request::new(Method::POST, "/api/v1/billing/quote", &[]).json(body)
}
/// POST /api/v1/billing/change — makeChange
pub fn post_billing_change(body: &Change) -> Request<Changed> {
    Request::new(Method::POST, "/api/v1/billing/change", &[]).json(body)
}
/// POST /api/v1/billing/change/undo — takeBack
pub fn post_billing_change_undo(body: &Waiting) -> Request<Changed> {
    Request::new(Method::POST, "/api/v1/billing/change/undo", &[]).json(body)
}
/// GET /api/v1/billing/founded — fetchFounded
pub fn get_billing_founded() -> Request<Founded> {
    Request::new(Method::GET, "/api/v1/billing/founded", &[])
}
/// POST /api/v1/billing/founded/{id}/cancel — cancelFounded
pub fn post_billing_founded_id_cancel(id: &str, body: &CancelFounded) -> Request<CanceledFounded> {
    Request::new(Method::POST, "/api/v1/billing/founded/{id}/cancel", &[id]).json(body)
}
