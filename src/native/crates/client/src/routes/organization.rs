// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Organization membership and invitations.

use super::Operation;
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(OrganizationResponse {
    organization: Organization = "organization",
    account_id: String = "accountId",
});
record!(Organization {
    id: String = "id",
    name: String = "name",
    unnamed: bool = "unnamed",
    plan: String = "plan",
    license_type: String = "licenseType",
    invite_people: bool = "invitePeople",
    people: i64 = "people",
    invited: i64 = "invited",
    seats: i64 = "seats",
    seats_unknown: bool = "seatsUnknown",
    ordered: i64 = "ordered",
    plans_url: String = "plansUrl",
    members: Vec<Member> = "members",
    deletable: bool = "deletable",
});
record!(Member {
    user_id: String = "userId",
    name: String = "name",
    email: String = "email",
    picture: String = "picture",
    role: String = "role",
    founder: bool = "founder",
    joined_at: String = "joinedAt",
});
record!(CreateRequest {
    name: String = "name",
});
record!(RenameRequest {
    name: String = "name",
});
record!(DeleteRequest {
    name: String = "name",
});
record!(WorkplacesResponse {
    accounts: Vec<Workplace> = "accounts",
    can_create: bool = "canCreate",
    unsubscribed: Unsubscribed = "unsubscribed",
});
record!(Workplace {
    account_id: String = "accountId",
    name: String = "name",
    role: String = "role",
    founder: bool = "founder",
});
record!(Unsubscribed {
    account_id: String = "accountId",
    name: String = "name",
    url: String = "url",
});
record!(RoleRequest {
    role: String = "role",
});
record!(InvitationsResponse {
    invite_people: bool = "invitePeople",
    people: i64 = "people",
    seats: i64 = "seats",
    invitations: Vec<Invitation> = "invitations",
});
record!(Invitation {
    id: String = "id",
    email: String = "email",
    role: String = "role",
    invited_by: String = "invitedBy",
    created_at: String = "createdAt",
    expires_at: String = "expiresAt",
});
record!(InvitationResponse {
    invitation: Invitation = "invitation",
    link: String = "link",
});
record!(InviteRequest {
    email: String = "email",
    role: String = "role",
});
record!(InvitedListResponse {
    invitations: Vec<Invited> = "invitations",
});
record!(Invited {
    id: String = "id",
    organization_name: String = "organizationName",
    invited_by_name: String = "invitedByName",
    role: String = "role",
    email: String = "email",
    expires_at: String = "expiresAt",
});
record!(InvitedResponse {
    invitation: Invited = "invitation",
    email_matches: bool = "emailMatches",
});
record!(TokenRequest {
    token: String = "token",
});
record!(AcceptedResponse {
    account_id: String = "accountId",
});

/// GET /api/v1/organization — fetchOrganization
pub fn get_organization() -> Request<OrganizationResponse> {
    Request::new(Method::GET, "/api/v1/organization", &[])
}
/// POST /api/v1/organization — createOrganization
pub fn post_organization(body: &CreateRequest) -> Request<OrganizationResponse> {
    Request::new(Method::POST, "/api/v1/organization", &[]).json(body)
}
/// PUT /api/v1/organization — renameOrganization
pub fn put_organization(body: &RenameRequest) -> Request<OrganizationResponse> {
    Request::new(Method::PUT, "/api/v1/organization", &[]).json(body)
}
/// DELETE /api/v1/organization — deleteOrganization
pub fn delete_organization(body: &DeleteRequest) -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization", &[]).json(body)
}
/// GET /api/v1/organizations — fetchWorkplaces
pub fn get_organizations() -> Request<WorkplacesResponse> {
    Request::new(Method::GET, "/api/v1/organizations", &[])
}
/// PUT /api/v1/organization/members/{id} — setMemberRole
pub fn put_organization_members_id(id: &str, body: &RoleRequest) -> Request<OrganizationResponse> {
    Request::new(Method::PUT, "/api/v1/organization/members/{id}", &[id]).json(body)
}
/// DELETE /api/v1/organization/members/{id} — removeMember
pub fn delete_organization_members_id(id: &str) -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization/members/{id}", &[id])
}
/// DELETE /api/v1/organization/membership — leaveOrganization
pub fn delete_organization_membership() -> Request<Operation> {
    Request::new(Method::DELETE, "/api/v1/organization/membership", &[])
}
/// GET /api/v1/organization/invitations — fetchInvitations
pub fn get_organization_invitations() -> Request<InvitationsResponse> {
    Request::new(Method::GET, "/api/v1/organization/invitations", &[])
}
/// POST /api/v1/organization/invitations — inviteMember
pub fn post_organization_invitations(body: &InviteRequest) -> Request<InvitationResponse> {
    Request::new(Method::POST, "/api/v1/organization/invitations", &[]).json(body)
}
/// DELETE /api/v1/organization/invitations/{id} — takeBackInvitation
pub fn delete_organization_invitations_id(id: &str) -> Request<Operation> {
    Request::new(
        Method::DELETE,
        "/api/v1/organization/invitations/{id}",
        &[id],
    )
}
/// POST /api/v1/organization/invitations/{id}/send — sendInvitationAgain
pub fn post_organization_invitations_id_send(id: &str) -> Request<InvitationResponse> {
    Request::new(
        Method::POST,
        "/api/v1/organization/invitations/{id}/send",
        &[id],
    )
}
/// GET /api/v1/organization-invitations — fetchMyInvitations
pub fn get_incoming_organization_invitations() -> Request<InvitedListResponse> {
    Request::new(Method::GET, "/api/v1/organization-invitations", &[])
}
/// POST /api/v1/organization-invitations/open — openInvitation
pub fn post_organization_invitations_open(body: &TokenRequest) -> Request<InvitedResponse> {
    Request::new(Method::POST, "/api/v1/organization-invitations/open", &[]).json(body)
}
/// POST /api/v1/organization-invitations/later — askLater
pub fn post_organization_invitations_later() -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/organization-invitations/later", &[])
}
/// POST /api/v1/organization-invitations/{id}/accept — acceptInvitation
pub fn post_organization_invitations_id_accept(id: &str) -> Request<AcceptedResponse> {
    Request::new(
        Method::POST,
        "/api/v1/organization-invitations/{id}/accept",
        &[id],
    )
}
/// POST /api/v1/organization-invitations/{id}/decline — declineInvitation
pub fn post_organization_invitations_id_decline(id: &str) -> Request<Operation> {
    Request::new(
        Method::POST,
        "/api/v1/organization-invitations/{id}/decline",
        &[id],
    )
}
/// POST /api/v1/auth/invitation — previewInvitation
pub fn post_auth_invitation(body: &TokenRequest) -> Request<InvitedResponse> {
    Request::new(Method::POST, "/api/v1/auth/invitation", &[]).json(body)
}
/// POST /api/v1/auth/invitation/yes — agreeToInvitation
pub fn post_auth_invitation_yes(body: &TokenRequest) -> Request<AcceptedResponse> {
    Request::new(Method::POST, "/api/v1/auth/invitation/yes", &[]).json(body)
}
