// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Organization membership and invitations.

use super::Operation;
use crate::api::Request;
use http::Method;

record!(OrganizationResponse {
    organization: Organization,
    account_id: String,
});
record!(Organization {
    id: String,
    name: String,
    unnamed: bool,
    plan: String,
    license_type: String,
    invite_people: bool,
    people: i64,
    invited: i64,
    seats: i64,
    seats_unknown: bool,
    ordered: i64,
    plans_url: String,
    members: Vec<Member>,
    deletable: bool,
});
record!(Member {
    user_id: String,
    name: String,
    email: String,
    picture: String,
    role: String,
    founder: bool,
    joined_at: String,
});
record!(CreateRequest { name: String });
record!(RenameRequest { name: String });
record!(DeleteRequest { name: String });
record!(WorkplacesResponse {
    accounts: Vec<Workplace>,
    can_create: bool,
    unsubscribed: Unsubscribed,
});
record!(Workplace {
    account_id: String,
    name: String,
    role: String,
    founder: bool,
});
record!(Unsubscribed {
    account_id: String,
    name: String,
    url: String,
});
record!(MoveWorkspaceRequest { account_id: String });
record!(RoleRequest { role: String });
record!(InvitationsResponse {
    invite_people: bool,
    people: i64,
    seats: i64,
    invitations: Vec<Invitation>,
});
record!(Invitation {
    id: String,
    email: String,
    role: String,
    invited_by: String,
    created_at: String,
    expires_at: String,
});
record!(InvitationResponse {
    invitation: Invitation,
    link: String,
});
record!(InviteRequest {
    email: String,
    role: String,
});
record!(InvitedListResponse {
    invitations: Vec<Invited>,
});
record!(Invited {
    id: String,
    organization_name: String,
    invited_by_name: String,
    role: String,
    email: String,
    expires_at: String,
});
record!(InvitedResponse {
    invitation: Invited,
    email_matches: bool,
});
record!(TokenRequest { token: String });
record!(AcceptedResponse { account_id: String });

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
/// POST /api/v1/organization/workspaces/{id}/move — moveWorkspace
pub fn post_organization_workspaces_id_move(id: &str, body: &MoveWorkspaceRequest) -> Request<()> {
    Request::new(
        Method::POST,
        "/api/v1/organization/workspaces/{id}/move",
        &[id],
    )
    .json(body)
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

record!(MoveStatus {
    state: String,
    account_id: String,
    why: String,
});
record!(MovePreview {
    name: String,
    refusals: Vec<String>,
    staying: Vec<serde_json::Value>,
    loses_git_lab: bool = "losesGitLab",
    merges: Vec<serde_json::Value>,
    apart: Vec<serde_json::Value>,
});
record!(MoveAccountRequest {
    account_id: String,
    name: String,
    merges: Vec<serde_json::Value>,
});

/// GET /api/v1/organization/move — fetchMove
pub fn get_organization_move() -> Request<MoveStatus> {
    Request::new(Method::GET, "/api/v1/organization/move", &[])
}
/// GET /api/v1/organization/move/{id} — previewMove
pub fn get_organization_move_id(id: &str) -> Request<MovePreview> {
    Request::new(Method::GET, "/api/v1/organization/move/{id}", &[id])
}
/// POST /api/v1/organization/move — moveEverything
pub fn post_organization_move(body: &MoveAccountRequest) -> Request<MoveStatus> {
    Request::new(Method::POST, "/api/v1/organization/move", &[]).json(body)
}
