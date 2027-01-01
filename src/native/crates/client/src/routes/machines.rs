// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Maintenance, machines and agent sessions.

use crate::api::Request;
use http::Method;
use serde_json::Value;

record!(MaintenanceNotice {
    active: bool,
    message: String,
    ends_at: String,
});
record!(ListMachinesResponse {
    machines: Vec<MachineView>,
});
record!(MachineView {
    id: String,
    name: String,
    hostname: String,
    os: String,
    arch: String,
    version: String,
    enabled: bool,
    online: bool,
    last_seen_at: String,
    created_at: String,
    available_version: String,
    credential_stale: bool,
    needs_confirmation: bool,
    token_not_kept: bool,
    connected_from: String,
    connected_since: String,
    will_need_confirmation: bool,
    needs_update: bool,
    sessions: i64,
    max_sessions: i64,
    session_limit: i64,
    session_ceiling: i64,
    session_limit_from: String,
    metrics: MachineMetricsView,
    agents: Vec<AgentState>,
});
record!(MachineMetricsView {
    mem_total: i64,
    mem_available: i64,
    cpu_percent: f64,
    load_avg: Vec<f64>,
    uptime_sec: i64,
    disks: Vec<MachineDiskView>,
    reported_at: String,
});
record!(MachineDiskView {
    mount: String,
    total: i64,
    free: i64,
});
record!(AgentState {
    state: String,
    paused_until: String,
    machine_id: String,
    model: String,
    task_id: String,
    last_activity_at: String,
    no_answer_since: String,
    terminal: AgentTerminal,
});
record!(AgentTerminal {
    note: String,
    question: String,
    last_screen: String,
    last_screen_at: String,
});
record!(GetMachineResponse {
    machine: MachineView,
});
record!(UpdateMachineResponse {
    machine: MachineView,
});
record!(MachineChanges {
    name: String,
    enabled: bool,
    max_sessions: i64,
});
record!(CreateEnrolmentCodeResponse {
    code: String,
    expires_at: String,
});
record!(Operation { status: String });
record!(RestartMachine { version: String });
record!(MachineConfirmation {
    connected_from: String,
});
record!(ListSessionsResponse {
    sessions: Vec<SessionView>,
});
record!(SessionView {
    id: String,
    machine_id: String,
    machine_name: String,
    workspace_id: String,
    workspace_name: String,
    kind: String,
    agent: String,
    model: String,
    effort: String,
    asking: bool,
    status: String,
    exit_code: i64,
    restored: bool,
    cols: i64,
    rows: i64,
    started_at: String,
    ended_at: String,
    created_at: String,
});
record!(AcpAgents {
    agents: Vec<Value>,
});
record!(MachineCustomAgents {
    agents: Vec<MachineCustomAgent>,
    unavailable: String,
    error: String,
});
record!(MachineCustomAgent {
    id: String,
    name: String,
    command: Vec<String>,
});
record!(SaveMachineCustomAgentRequest {
    name: String,
    command: Vec<String>,
});
record!(MachineAcpGateway {
    program: String,
    default: String,
    unavailable: String,
    error: String,
});
record!(SetMachineAcpGatewayRequest { program: String });
record!(AgentSignIn {
    agent: String,
    ways: Vec<AgentSignInWay>,
});
record!(AgentSignInWay {
    id: String,
    kind: String,
    name: String,
    key_label: String,
    key_link: String,
    saved: bool,
});
record!(SaveAgentKeyRequest {
    agent: String,
    way: String,
    key: String,
});
record!(AcpRegistryAgents {
    agents: Vec<AcpRegistryAgent>,
});
record!(AcpRegistryAgent {
    id: String,
    name: String,
    version: String,
    description: String,
    runtimes: Vec<String>,
});
record!(WorkspaceSessionResponse {
    session: SessionView,
    sessions: Vec<SessionView>,
});
record!(CreateSessionResponse {
    session: SessionView,
});
record!(LaunchAgent {
    machine_id: String,
    kind: String,
    model: String,
    effort: String,
    autocompact: String,
    agent: String,
    mode: String,
    allow_unverified: bool,
    acp_version: String,
    cols: i64,
    rows: i64,
});
record!(AcpModels {
    models: Vec<Value>,
});
record!(StartAgentSignInRequest {
    machine_id: String,
    agent: String,
    way: String,
    allow_unverified: bool,
    cols: i64,
    rows: i64,
});
record!(GetSessionResponse {
    session: SessionView,
});
record!(TerminalSize {
    rows: i64,
    cols: i64,
});
record!(TerminalTicketResponse {
    ticket: String,
    expires_in: i64,
});

/// GET /api/v1/maintenance — fetchMaintenance
pub fn get_maintenance() -> Request<MaintenanceNotice> {
    Request::new(Method::GET, "/api/v1/maintenance", &[])
}
/// GET /api/v1/machines — fetchMachines
pub fn get_machines() -> Request<ListMachinesResponse> {
    Request::new(Method::GET, "/api/v1/machines", &[])
}
/// GET /api/v1/machines/{id} — getMachine
pub fn get_machines_id(id: &str) -> Request<GetMachineResponse> {
    Request::new(Method::GET, "/api/v1/machines/{id}", &[id])
}
/// PATCH /api/v1/machines/{id} — updateMachine
pub fn patch_machines_id(id: &str, body: &MachineChanges) -> Request<UpdateMachineResponse> {
    Request::new(Method::PATCH, "/api/v1/machines/{id}", &[id]).json(body)
}
/// DELETE /api/v1/machines/{id} — deleteMachine
pub fn delete_machines_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/machines/{id}", &[id])
}
/// POST /api/v1/machines/codes — createEnrolmentCode
pub fn post_machines_codes() -> Request<CreateEnrolmentCodeResponse> {
    Request::new(Method::POST, "/api/v1/machines/codes", &[]).json(&serde_json::json!({}))
}
/// POST /api/v1/machines/{id}/restart — restartDaemon
pub fn post_machines_id_restart(id: &str, body: &RestartMachine) -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/machines/{id}/restart", &[id]).json(body)
}
/// POST /api/v1/machines/{id}/confirm — confirmMachine
pub fn post_machines_id_confirm(id: &str, body: &MachineConfirmation) -> Request<Operation> {
    Request::new(Method::POST, "/api/v1/machines/{id}/confirm", &[id]).json(body)
}
/// GET /api/v1/machines/{id}/sessions — fetchMachineSessions
pub fn get_machines_id_sessions(id: &str) -> Request<ListSessionsResponse> {
    Request::new(Method::GET, "/api/v1/machines/{id}/sessions", &[id])
}
/// GET /api/v1/machines/{id}/acp-agents — fetchAcpAgents
pub fn get_machines_id_acp_agents(id: &str) -> Request<AcpAgents> {
    Request::new(Method::GET, "/api/v1/machines/{id}/acp-agents", &[id])
}
/// GET /api/v1/machines/{id}/custom-agents — fetchMachineCustomAgents
pub fn get_machines_id_custom_agents(id: &str) -> Request<MachineCustomAgents> {
    Request::new(Method::GET, "/api/v1/machines/{id}/custom-agents", &[id])
}
/// PUT /api/v1/machines/{id}/custom-agents/{agent} — saveMachineCustomAgent
pub fn put_machines_id_custom_agents_agent(
    id: &str,
    agent: &str,
    body: &SaveMachineCustomAgentRequest,
) -> Request<MachineCustomAgents> {
    Request::new(
        Method::PUT,
        "/api/v1/machines/{id}/custom-agents/{agent}",
        &[id, agent],
    )
    .json(body)
}
/// DELETE /api/v1/machines/{id}/custom-agents/{agent} — removeMachineCustomAgent
pub fn delete_machines_id_custom_agents_agent(
    id: &str,
    agent: &str,
) -> Request<MachineCustomAgents> {
    Request::new(
        Method::DELETE,
        "/api/v1/machines/{id}/custom-agents/{agent}",
        &[id, agent],
    )
}
/// GET /api/v1/machines/{id}/acp-gateway — fetchMachineAcpGateway
pub fn get_machines_id_acp_gateway(id: &str) -> Request<MachineAcpGateway> {
    Request::new(Method::GET, "/api/v1/machines/{id}/acp-gateway", &[id])
}
/// PUT /api/v1/machines/{id}/acp-gateway — setMachineAcpGateway
pub fn put_machines_id_acp_gateway(
    id: &str,
    body: &SetMachineAcpGatewayRequest,
) -> Request<MachineAcpGateway> {
    Request::new(Method::PUT, "/api/v1/machines/{id}/acp-gateway", &[id]).json(body)
}
/// GET /api/v1/machines/{id}/agent-sign-in — fetchAgentSignIn
pub fn get_machines_id_agent_sign_in(id: &str) -> Request<AgentSignIn> {
    Request::new(Method::GET, "/api/v1/machines/{id}/agent-sign-in", &[id])
}
/// PUT /api/v1/machines/{id}/agent-sign-in/key — saveAgentKey
pub fn put_machines_id_agent_sign_in_key(
    id: &str,
    body: &SaveAgentKeyRequest,
) -> Request<Operation> {
    Request::new(
        Method::PUT,
        "/api/v1/machines/{id}/agent-sign-in/key",
        &[id],
    )
    .json(body)
}
/// GET /api/v1/acp-registry/agents — fetchAcpRegistryAgents
pub fn get_acp_registry_agents() -> Request<AcpRegistryAgents> {
    Request::new(Method::GET, "/api/v1/acp-registry/agents", &[])
}
/// GET /api/v1/workspaces/{id}/session — fetchWorkspaceSession, fetchWorkspaceSessions
pub fn get_workspaces_id_session(id: &str) -> Request<WorkspaceSessionResponse> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/session", &[id])
}
/// POST /api/v1/workspaces/{id}/agent — launchAgent
pub fn post_workspaces_id_agent(id: &str, body: &LaunchAgent) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent", &[id]).json(body)
}
/// GET /api/v1/workspaces/{id}/acp-models — fetchAcpModels
pub fn get_workspaces_id_acp_models(id: &str) -> Request<AcpModels> {
    Request::new(Method::GET, "/api/v1/workspaces/{id}/acp-models", &[id])
}
/// POST /api/v1/workspaces/{id}/agent/sign-in — startAgentSignIn
pub fn post_workspaces_id_agent_sign_in(
    id: &str,
    body: &StartAgentSignInRequest,
) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/workspaces/{id}/agent/sign-in", &[id]).json(body)
}
/// GET /api/v1/sessions/{id} — getSession
pub fn get_sessions_id(id: &str) -> Request<GetSessionResponse> {
    Request::new(Method::GET, "/api/v1/sessions/{id}", &[id])
}
/// DELETE /api/v1/sessions/{id} — killSession
pub fn delete_sessions_id(id: &str) -> Request<()> {
    Request::new(Method::DELETE, "/api/v1/sessions/{id}", &[id])
}
/// POST /api/v1/sessions/{id}/interrupt — interruptSession
pub fn post_sessions_id_interrupt(id: &str) -> Request<()> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/interrupt", &[id])
}
/// POST /api/v1/sessions/{id}/restart — restartSession
pub fn post_sessions_id_restart(id: &str, body: &TerminalSize) -> Request<CreateSessionResponse> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/restart", &[id]).json(body)
}
/// POST /api/v1/sessions/{id}/terminal/ticket — terminalTicket
pub fn post_sessions_id_terminal_ticket(id: &str) -> Request<TerminalTicketResponse> {
    Request::new(Method::POST, "/api/v1/sessions/{id}/terminal/ticket", &[id])
}
