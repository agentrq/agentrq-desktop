// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Team projects, milestones and issues.

use super::{TeamOwner, TeamTask, TeamWorkspace};
use crate::api::Request;
use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;

record!(IssueKeyResponse {
    issue_key: String = "issueKey",
});
record!(SetIssueKeyRequest {
    issue_key: String = "issueKey",
});
record!(SearchProjectsResponse {
    projects: Vec<Project> = "projects",
    next_cursor: String = "nextCursor",
    caps: ProjectTeamCaps = "caps",
});
record!(Project {
    id: String = "id",
    team_id: String = "teamId",
    name: String = "name",
    summary: String = "summary",
    description: String = "description",
    icon: String = "icon",
    color: String = "color",
    status: String = "status",
    priority: String = "priority",
    lead: TeamOwner = "lead",
    start_date: String = "startDate",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    created_by: TeamOwner = "createdBy",
    created_by_workspace_id: String = "createdByWorkspaceId",
    version: i64 = "version",
    counts: Value = "counts",
    progress: ProjectProgress = "progress",
    working: ProjectPeople = "working",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(ProjectProgress {
    completed: i64 = "completed",
    total: i64 = "total",
    rejected: i64 = "rejected",
});
record!(ProjectPeople {
    people: Vec<TeamOwner> = "people",
    total: i64 = "total",
});
record!(ProjectTeamCaps {
    max_projects: i64 = "maxProjects",
    max_active_projects: i64 = "maxActiveProjects",
    project_count: i64 = "projectCount",
    active_project_count: i64 = "activeProjectCount",
});
record!(ProjectResponse {
    project: Project = "project",
    milestones: Vec<ProjectMilestone> = "milestones",
    links: Vec<ProjectLink> = "links",
    workspaces: Vec<ProjectWorkspace> = "workspaces",
    caps: ProjectCaps = "caps",
});
record!(ProjectMilestone {
    id: String = "id",
    project_id: String = "projectId",
    name: String = "name",
    description: String = "description",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    version: i64 = "version",
    done: i64 = "done",
    total: i64 = "total",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(ProjectLink {
    id: String = "id",
    project_id: String = "projectId",
    kind: String = "kind",
    provider: String = "provider",
    url: String = "url",
    doc_id: String = "docId",
    title: String = "title",
    added_by: TeamOwner = "addedBy",
    by_workspace_id: String = "byWorkspaceId",
    created_at: String = "createdAt",
});
record!(ProjectWorkspace {
    project_id: String = "projectId",
    workspace_id: String = "workspaceId",
    name: String = "name",
    team_workspace_id: String = "teamWorkspaceId",
    shared_name: String = "sharedName",
    owner: TeamOwner = "owner",
    created_at: String = "createdAt",
});
record!(ProjectCaps {
    max_milestones: i64 = "maxMilestones",
    max_links: i64 = "maxLinks",
    max_workspaces: i64 = "maxWorkspaces",
    max_issues: i64 = "maxIssues",
    max_links_per_issue: i64 = "maxLinksPerIssue",
    max_blockers_per_issue: i64 = "maxBlockersPerIssue",
});
record!(ProjectRequest {
    version: i64 = "version",
    name: String = "name",
    summary: String = "summary",
    description: String = "description",
    icon: String = "icon",
    color: String = "color",
    status: String = "status",
    priority: String = "priority",
    lead_user_id: String = "leadUserId",
    start_date: String = "startDate",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
    issue_key: String = "issueKey",
    team_version: i64 = "teamVersion",
});
record!(MilestoneRequest {
    version: i64 = "version",
    name: String = "name",
    description: String = "description",
    target_date: String = "targetDate",
    sort_order: f64 = "sortOrder",
});
record!(ProjectLinkRequest {
    url: String = "url",
    doc_id: String = "docId",
    title: String = "title",
});
record!(ProjectWorkspaceRequest {
    workspace_id: String = "workspaceId",
});
record!(SearchIssuesResponse {
    issues: Vec<Issue> = "issues",
    next_cursor: String = "nextCursor",
});
record!(Issue {
    id: String = "id",
    team_id: String = "teamId",
    number: i64 = "number",
    identifier: String = "identifier",
    project_id: String = "projectId",
    project_name: String = "projectName",
    milestone_id: String = "milestoneId",
    milestone_name: String = "milestoneName",
    parent_id: String = "parentId",
    title: String = "title",
    description: String = "description",
    status: String = "status",
    status_by_hand: bool = "statusByHand",
    priority: String = "priority",
    sort_order: f64 = "sortOrder",
    created_by: TeamOwner = "createdBy",
    created_by_workspace_id: String = "createdByWorkspaceId",
    trigger_id: String = "triggerId",
    task_id: String = "taskId",
    task_status: String = "taskStatus",
    workspace: IssueWorkspace = "workspace",
    assignee: TeamOwner = "assignee",
    worker: TeamOwner = "worker",
    agent: String = "agent",
    due_date: String = "dueDate",
    started_at: String = "startedAt",
    completed_at: String = "completedAt",
    sub_issues: i64 = "subIssues",
    sub_issues_completed: i64 = "subIssuesCompleted",
    tasks: i64 = "tasks",
    tasks_completed: i64 = "tasksCompleted",
    tasks_rejected: i64 = "tasksRejected",
    blocked_by_open: i64 = "blockedByOpen",
    open_blockers: Vec<String> = "openBlockers",
    version: i64 = "version",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(IssueWorkspace {
    workspace_id: String = "workspaceId",
    team_workspace_id: String = "teamWorkspaceId",
    name: String = "name",
});
record!(IssueResponse {
    issue: Issue = "issue",
    parent: Issue = "parent",
    sub_issues: Vec<Issue> = "subIssues",
    tasks: Vec<IssueTask> = "tasks",
    links: Vec<IssueLink> = "links",
    blocked_by: Vec<IssueBlocker> = "blockedBy",
    blocks: Vec<IssueBlocker> = "blocks",
});
record!(IssueTask {
    task_id: String = "taskId",
    title: String = "title",
    status: String = "status",
    owner: TeamOwner = "owner",
    workspace: IssueWorkspace = "workspace",
    agent: String = "agent",
    created_at: String = "createdAt",
    updated_at: String = "updatedAt",
});
record!(IssueLink {
    id: String = "id",
    issue_id: String = "issueId",
    kind: String = "kind",
    provider: String = "provider",
    url: String = "url",
    doc_id: String = "docId",
    task_id: String = "taskId",
    title: String = "title",
    source: String = "source",
    from_task_id: String = "fromTaskId",
    from_task_title: String = "fromTaskTitle",
    added_by: TeamOwner = "addedBy",
    by_workspace_id: String = "byWorkspaceId",
    agent: String = "agent",
    workspace: String = "workspace",
    created_at: String = "createdAt",
});
record!(IssueBlocker {
    id: String = "id",
    identifier: String = "identifier",
    title: String = "title",
    status: String = "status",
    project_id: String = "projectId",
});
record!(IssueRequest {
    version: i64 = "version",
    title: String = "title",
    description: String = "description",
    status: String = "status",
    priority: String = "priority",
    project_id: String = "projectId",
    milestone_id: String = "milestoneId",
    parent_id: String = "parentId",
    assignee_user_id: String = "assigneeUserId",
    due_date: String = "dueDate",
    sort_order: f64 = "sortOrder",
});
record!(WorkOnIssueResponse {
    issue: IssueResponse = "issue",
    task: TeamTask = "task",
    workspace: TeamWorkspace = "workspace",
    mapped_workspace_id: String = "mappedWorkspaceId",
    open_blockers: Vec<IssueBlocker> = "openBlockers",
});
record!(WorkOnIssueRequest {
    workspace_id: String = "workspaceId",
    assignee: String = "assignee",
    allow_all_commands: bool = "allowAllCommands",
    clear_context: bool = "clearContext",
    chosen_agent: String = "chosenAgent",
    chosen_model: String = "chosenModel",
    chosen_effort: String = "chosenEffort",
    title: String = "title",
    body: String = "body",
});
record!(IssueLinkRequest {
    url: String = "url",
    title: String = "title",
    doc_id: String = "docId",
});
record!(IssueBlockerRequest {
    blocker_id: String = "blockerId",
});
record!(IssueHistoryResponse {
    activities: Vec<IssueActivity> = "activities",
    next_cursor: String = "nextCursor",
});
record!(IssueActivity {
    id: String = "id",
    issue_id: String = "issueId",
    action: String = "action",
    actor: TeamOwner = "actor",
    by_workspace_id: String = "byWorkspaceId",
    agent: String = "agent",
    from_id: String = "fromId",
    to_id: String = "toId",
    from: String = "from",
    to: String = "to",
    task_id: String = "taskId",
    task_title: String = "taskTitle",
    workspace: String = "workspace",
    link_id: String = "linkId",
    link_kind: String = "linkKind",
    link_title: String = "linkTitle",
    link_url: String = "linkUrl",
    created_at: String = "createdAt",
});

/// GET /api/v1/teams/{team}/issue-key — getTeamIssueKey
pub fn get_teams_team_issue_key(team: &str) -> Request<IssueKeyResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issue-key", &[team])
}
/// PUT /api/v1/teams/{team}/issue-key — setTeamIssueKey
pub fn put_teams_team_issue_key(
    team: &str,
    body: &SetIssueKeyRequest,
) -> Request<IssueKeyResponse> {
    Request::new(Method::PUT, "/api/v1/teams/{team}/issue-key", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/projects — searchProjects
pub fn get_teams_team_projects(team: &str) -> Request<SearchProjectsResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/projects", &[team])
}
/// POST /api/v1/teams/{team}/projects — createProject
pub fn post_teams_team_projects(team: &str, body: &ProjectRequest) -> Request<ProjectResponse> {
    Request::new(Method::POST, "/api/v1/teams/{team}/projects", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/projects/{id} — getProject
pub fn get_teams_team_projects_id(team: &str, id: &str) -> Request<ProjectResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
}
/// PATCH /api/v1/teams/{team}/projects/{id} — updateProject
pub fn patch_teams_team_projects_id(
    team: &str,
    id: &str,
    body: &ProjectRequest,
) -> Request<Project> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id} — deleteProject
pub fn delete_teams_team_projects_id(team: &str, id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}",
        &[team, id],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/milestones — createMilestone
pub fn post_teams_team_projects_id_milestones(
    team: &str,
    id: &str,
    body: &MilestoneRequest,
) -> Request<ProjectMilestone> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/milestones",
        &[team, id],
    )
    .json(body)
}
/// PATCH /api/v1/teams/{team}/projects/{id}/milestones/{milestone} — updateMilestone
pub fn patch_teams_team_projects_id_milestones_milestone(
    team: &str,
    id: &str,
    milestone: &str,
    body: &MilestoneRequest,
) -> Request<ProjectMilestone> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/projects/{id}/milestones/{milestone}",
        &[team, id, milestone],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/milestones/{milestone} — deleteMilestone
pub fn delete_teams_team_projects_id_milestones_milestone(
    team: &str,
    id: &str,
    milestone: &str,
) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/milestones/{milestone}",
        &[team, id, milestone],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/links — addProjectLink
pub fn post_teams_team_projects_id_links(
    team: &str,
    id: &str,
    body: &ProjectLinkRequest,
) -> Request<ProjectLink> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/links/{link} — removeProjectLink
pub fn delete_teams_team_projects_id_links_link(team: &str, id: &str, link: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/links/{link}",
        &[team, id, link],
    )
}
/// POST /api/v1/teams/{team}/projects/{id}/workspaces — addProjectWorkspace
pub fn post_teams_team_projects_id_workspaces(
    team: &str,
    id: &str,
    body: &ProjectWorkspaceRequest,
) -> Request<ProjectWorkspace> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/projects/{id}/workspaces",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/projects/{id}/workspaces/{workspace} — removeProjectWorkspace
pub fn delete_teams_team_projects_id_workspaces_workspace(
    team: &str,
    id: &str,
    workspace: &str,
) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/projects/{id}/workspaces/{workspace}",
        &[team, id, workspace],
    )
}
/// GET /api/v1/teams/{team}/issues — searchIssues
pub fn get_teams_team_issues(team: &str) -> Request<SearchIssuesResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issues", &[team])
}
/// POST /api/v1/teams/{team}/issues — createIssue
pub fn post_teams_team_issues(team: &str, body: &IssueRequest) -> Request<IssueResponse> {
    Request::new(Method::POST, "/api/v1/teams/{team}/issues", &[team]).json(body)
}
/// GET /api/v1/teams/{team}/issues/{id} — getIssue
pub fn get_teams_team_issues_id(team: &str, id: &str) -> Request<IssueResponse> {
    Request::new(Method::GET, "/api/v1/teams/{team}/issues/{id}", &[team, id])
}
/// PATCH /api/v1/teams/{team}/issues/{id} — updateIssue
pub fn patch_teams_team_issues_id(team: &str, id: &str, body: &IssueRequest) -> Request<Issue> {
    Request::new(
        Method::PATCH,
        "/api/v1/teams/{team}/issues/{id}",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id} — deleteIssue
pub fn delete_teams_team_issues_id(team: &str, id: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}",
        &[team, id],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/work — workOnIssue
pub fn post_teams_team_issues_id_work(
    team: &str,
    id: &str,
    body: &WorkOnIssueRequest,
) -> Request<WorkOnIssueResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/work",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/tasks/{task} — unlinkIssueTask
pub fn delete_teams_team_issues_id_tasks_task(team: &str, id: &str, task: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/tasks/{task}",
        &[team, id, task],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/links — addIssueLink
pub fn post_teams_team_issues_id_links(
    team: &str,
    id: &str,
    body: &IssueLinkRequest,
) -> Request<IssueLink> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/links",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/links/{link} — removeIssueLink
pub fn delete_teams_team_issues_id_links_link(team: &str, id: &str, link: &str) -> Request<()> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/links/{link}",
        &[team, id, link],
    )
}
/// POST /api/v1/teams/{team}/issues/{id}/blockers — addIssueBlocker
pub fn post_teams_team_issues_id_blockers(
    team: &str,
    id: &str,
    body: &IssueBlockerRequest,
) -> Request<IssueResponse> {
    Request::new(
        Method::POST,
        "/api/v1/teams/{team}/issues/{id}/blockers",
        &[team, id],
    )
    .json(body)
}
/// DELETE /api/v1/teams/{team}/issues/{id}/blockers/{blocker} — removeIssueBlocker
pub fn delete_teams_team_issues_id_blockers_blocker(
    team: &str,
    id: &str,
    blocker: &str,
) -> Request<IssueResponse> {
    Request::new(
        Method::DELETE,
        "/api/v1/teams/{team}/issues/{id}/blockers/{blocker}",
        &[team, id, blocker],
    )
}
/// GET /api/v1/teams/{team}/issues/{id}/history — getIssueHistory
pub fn get_teams_team_issues_id_history(team: &str, id: &str) -> Request<IssueHistoryResponse> {
    Request::new(
        Method::GET,
        "/api/v1/teams/{team}/issues/{id}/history",
        &[team, id],
    )
}
