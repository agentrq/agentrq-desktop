// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Limits, plans, subscriptions and payments.

use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(LimitEntry {
    deletes_from: String = "deletesFrom",
    kind: String = "kind",
    value: String = "value",
});
record!(LimitCategory {
    title: String = "title",
    help: String = "help",
});
record!(LimitKind {
    key: String = "key",
    label: String = "label",
    help: String = "help",
    unit: String = "unit",
    category: LimitCategory = "category",
    least: i64 = "least",
    deletes: bool = "deletes",
});
record!(LimitPlan {
    id:i64 = "id",
    name:String = "name",
    agents_included:i64 = "agentsIncluded",
    limits:Vec<LimitEntry> = "limits",
});
record!(LimitDefaultsResponse {
    defaults: Vec<LimitEntry> = "defaults",
    kinds: Vec<LimitKind> = "kinds",
    plans: Vec<LimitPlan> = "plans",
    plans_away: bool = "plansAway",
});
record!(Plan {
    id: i64 = "id",
    name: String = "name",
    description: String = "description",
    state: String = "state",
    position: i64 = "position",
    trial_days: i64 = "trialDays",
    agents_included: i64 = "agentsIncluded",
    agents_most: i64 = "agentsMost",
    seat_month: i64 = "seatMonth",
    seat_year: i64 = "seatYear",
    agent_month: i64 = "agentMonth",
    agent_year: i64 = "agentYear",
    revision: i64 = "revision",
    warned: i64 = "warned",
    organizations: i64 = "organizations",
    missing: bool = "missing",
});
record!(LimitSaveDefaultsRequest {
    changes: Vec<LimitChange> = "changes",
});
record!(LimitChange {
    kind: String = "kind",
    value: String = "value",
    was: String = "was",
});
record!(LimitPreviewResponse {
    shorter: bool = "shorter",
    days: i64 = "days",
    tasks: i64 = "tasks",
    all: bool = "all",
    plans_away: bool = "plansAway",
});
record!(LimitPlanLimitsResponse {
    limits: Vec<LimitEntry> = "limits",
    kinds: Vec<LimitKind> = "kinds",
});
record!(LimitImpactResponse {
    organizations: i64 = "organizations",
    over: Value = "over",
    all: bool = "all",
});
record!(PlansResponse {
    plans: Vec<Plan> = "plans",
    lacks: String = "lacks",
    undecided: i64 = "undecided",
    reopened: i64 = "reopened",
    waiting: i64 = "waiting",
    unknown_price: i64 = "unknownPrice",
    canceled: i64 = "canceled",
    deletes: bool = "deletes",
    free_ends_at: String = "freeEndsAt",
    free_ending: i64 = "freeEnding",
    free_ends_for_all: bool = "freeEndsForAll",
});
record!(DecideResponse {
    decided: i64 = "decided",
});
record!(DecideRequest {
    free: bool = "free",
    selling: bool = "selling",
});
record!(CanceledResponse {
    organizations: Vec<CanceledOrganization> = "organizations",
    count: i64 = "count",
    deletes: bool = "deletes",
});
record!(CanceledOrganization {
    id: String = "id",
    name: String = "name",
    admins: Vec<String> = "admins",
    ended_at: String = "endedAt",
    deletes_at: String = "deletesAt",
    would_delete_at: String = "wouldDeleteAt",
    confirmed: bool = "confirmed",
    deleted_at: String = "deletedAt",
});
record!(ContentsResponse {
    workspaces: i64 = "workspaces",
    tasks: i64 = "tasks",
    files: i64 = "files",
    others: i64 = "others",
});
record!(FreePlanResponse {
    organizations: i64 = "organizations",
    kept: i64 = "kept",
    endings: Vec<FreeEnding> = "endings",
    ended: Vec<FreeEnding> = "ended",
    deleted: i64 = "deleted",
    mail: bool = "mail",
    selling: bool = "selling",
});
record!(FreeEnding {
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    organizations: i64 = "organizations",
    untold: i64 = "untold",
});
record!(EndFreeResponse {
    changed: i64 = "changed",
});
record!(EndFreeRequest {
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    organization_id: String = "organizationId",
    was: String = "was",
    was_deletes: String = "wasDeletes",
});
record!(DeleteFreeRequest {
    deletes_at: String = "deletesAt",
    was: String = "was",
});
record!(KeepFreeRequest {
    organization_id: String = "organizationId",
    keep: bool = "keep",
});
record!(FreeListResponse {
    organizations: Vec<FreeOrganization> = "organizations",
    count: i64 = "count",
});
record!(FreeOrganization {
    id: String = "id",
    name: String = "name",
    admins: Vec<String> = "admins",
    status: String = "status",
    kept: bool = "kept",
    ends_at: String = "endsAt",
    deletes_at: String = "deletesAt",
    deleted_at: String = "deletedAt",
});
record!(FindResponse {
    organizations: Vec<FreeOrganization> = "organizations",
});
record!(FindRequest {
    email: String = "email",
});
record!(Billing {
    status: String = "status",
    organization_id: String = "organizationId",
    plan: Offer = "plan",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
    people: i64 = "people",
    invited: i64 = "invited",
    seats_most: i64 = "seatsMost",
    trial_used: bool = "trialUsed",
    trial_elsewhere: bool = "trialElsewhere",
    can_subscribe: bool = "canSubscribe",
    has_customer: bool = "hasCustomer",
    billed: bool = "billed",
    paid_until: String = "paidUntil",
    ends_at: String = "endsAt",
    ended_at: String = "endedAt",
    deletes_at: String = "deletesAt",
    deleted_at: String = "deletedAt",
    free_ends_at: String = "freeEndsAt",
    pending_until: String = "pendingUntil",
    changing: bool = "changing",
    seats_unknown: bool = "seatsUnknown",
    ordered: i64 = "ordered",
    closed: bool = "closed",
    unknown_price: bool = "unknownPrice",
    seat_amount: i64 = "seatAmount",
    agent_amount: i64 = "agentAmount",
    adds_tax: bool = "addsTax",
    promotion_codes: bool = "promotionCodes",
    terms: Terms = "terms",
    refunds: String = "refunds",
    renewals: Value = "renewals",
    next: Next = "next",
    offers: Vec<Offer> = "offers",
    british: bool = "british",
    active_agents: i64 = "activeAgents",
});
record!(Offer {
    id: i64 = "id",
    name: String = "name",
    description: String = "description",
    trial_days: i64 = "trialDays",
    agents_included: i64 = "agentsIncluded",
    agents_most: i64 = "agentsMost",
    seat_month: i64 = "seatMonth",
    seat_year: i64 = "seatYear",
    agent_month: i64 = "agentMonth",
    agent_year: i64 = "agentYear",
    limits: Value = "limits",
    promises: Value = "promises",
});
record!(Terms {
    url: String = "url",
    version: String = "version",
});
record!(Next {
    from: String = "from",
    price_id: String = "priceId",
    plan: Offer = "plan",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
});
record!(Page {
    url: String = "url",
});
record!(Order {
    plan_id: i64 = "planId",
    period: String = "period",
    seats: i64 = "seats",
    seat_amount: i64 = "seatAmount",
    agent_amount: i64 = "agentAmount",
    trial_days: i64 = "trialDays",
    plan_name: String = "planName",
    adds_tax: bool = "addsTax",
    terms: Terms = "terms",
    refunds: String = "refunds",
    agrees_to_renew: bool = "agreesToRenew",
    renewal: String = "renewal",
    knows_deleted: bool = "knowsDeleted",
    reminders_shown: String = "remindersShown",
});
record!(Payment {
    amount: i64 = "amount",
    taxed: bool = "taxed",
    currency: String = "currency",
    on_its_way: bool = "onItsWay",
    discounted: bool = "discounted",
});
record!(Quote {
    at_once: bool = "atOnce",
    due: i64 = "due",
    due_taxed: bool = "dueTaxed",
    due_total: i64 = "dueTotal",
    at: String = "at",
    recurring: i64 = "recurring",
    recurring_taxed: bool = "recurringTaxed",
    recurring_total: i64 = "recurringTotal",
    from: String = "from",
    seats: i64 = "seats",
    people: i64 = "people",
    invited: i64 = "invited",
    agent_amount: i64 = "agentAmount",
    revision: i64 = "revision",
    discounted: bool = "discounted",
});
record!(Change {
    plan_id: i64 = "planId",
    period: String = "period",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
    quote: Quote = "quote",
});
record!(Changed {
    pay_url: String = "payUrl",
});
record!(Waiting {
    pending_until: String = "pendingUntil",
    from: String = "from",
    price_id: String = "priceId",
    seats: i64 = "seats",
    extra_agents: i64 = "extraAgents",
});
record!(Founded {
    subscriptions: Vec<FoundedSubscription> = "subscriptions",
});
record!(FoundedSubscription {
    organization_id: String = "organizationId",
    name: String = "name",
    standing: String = "standing",
    trial: bool = "trial",
    until: String = "until",
    waits: bool = "waits",
    data_days: i64 = "dataDays",
});
record!(CanceledFounded {
    until: String = "until",
});
record!(CancelFounded {
    until: String = "until",
});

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
