// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

export const now = '2026-10-14T12:00:00Z'
const owners = ['Kai Patel', 'Ola Chen'].map((name, i) => ({
  id: 'u' + i, userId: 'u' + i, name, email: 'user' + i + '@example.invalid',
}))
export const spaces = ['Observatory', 'Observatory-north', 'Observatory-east', 'Observatory-west', 'Observatory-south'].map((name, i) => ({
  id: 'w' + i, name, agentConnected: i !== 2, agentAsking: i === 3,
  ...(i && { forkOfId: 'w0' }),
}))
export const tasks = ['Compare nightly observations', 'Check the northern field for outliers before the next calibration and publish the corrected long exposure measurements', 'Review the catalogue', 'Verify timestamps'].map((title, i) => ({
  id: 't' + i, title, workspaceId: spaces[i].id, workspaceName: spaces[i].name,
  status: i === 1 ? 'blocked' : 'ongoing', owner: owners[i % 2],
  assignee: 'agent', createdAt: '2026-10-14T11:00:00Z', updatedAt: now,
}))
export const overview = tasks.map(t => ({
  workspaceId: t.workspaceId, tasks: [t], counts: { [t.status]: 1, queued: 2 },
}))
export const files = {
  markdown: '# Field notes\n\nCompare **north** and south\nacross two nights.\n\n- Check the gain\n- Review `drift.csv`\n\n' + 'A long observation with a soft\nbreak. '.repeat(160),
  csv: 'Region,Drift,Notes\nNorth,2,"clear, cool"\nEast,1,"late\nstart"\nWest,4\n',
  text: 'Field notes\n\n01:00   North\n02:00   East\n\n' + 'Calibration complete. '.repeat(36),
}
export const attachments = Object.keys(files).map((id, i) => ({
  id, filename: 'readings.' + ['md', 'csv', 'txt'][i], mimeType: 'text/' + ['markdown', 'csv', 'plain'][i],
}))
const team = { id: 'red', name: 'Sky survey' }
const organization = {
  id: 'org', name: 'North Ridge', plan: 'Pro', deletable: true,
  members: owners.map((o, i) => ({ ...o, role: i ? 'member' : 'admin' })),
}

export function fixture(path, state) {
  const member = state === 'member'
  const empty = state === 'empty'
  const list = empty ? [] : tasks
  if (path === '/auth/user') return {
    ...owners[+member], accountId: 'org', role: member ? 'member' : 'admin',
    addons: ['teams', 'authn', ...(state === 'core' ? [] : ['stripe'])],
    ...(member && { closed: { pages: ['/no-plan'] } }),
  }
  if (path === '/workspaces') return {
    workspaces: empty ? [] : [...spaces, { id: 'old', name: 'Archive', archivedAt: now }],
    hasArchived: !empty && state !== 'no-archive',
  }
  if (path === '/tasks/overview') return { workspaces: empty ? [] : overview }
  if (path === '/machines') return { machines: [{ id: 'm0', name: 'Station' }] }
  if (path === '/teams') return { teams: [team] }
  if (path === '/teams/red') return team
  if (path === '/teams/red/workspaces') return {
    workspaces: empty ? [] : owners.map((owner, i) => ({ id: 'w' + i, name: 'Observatory', teamWorkspaceId: 'sky', owner })),
  }
  if (path.endsWith('/tasks')) return { tasks: path.startsWith('/teams/') ? list.slice(0, 2) : list }
  if (path.endsWith('/tasks/t0')) return { task: { ...tasks[0], attachments, body: 'Compare readings.' }, messages: [] }
  if (path.startsWith('/workspaces/w') && path.split('/').length === 3) return { workspace: spaces.find(w => path.endsWith(w.id)) }
  if (path === '/organization') return { organization }
  if (path === '/organizations') return { accounts: [{ accountId: 'org', name: organization.name, role: member ? 'member' : 'admin' }] }
  if (path === '/billing/founded') return { subscriptions: [{ organizationId: 'org', name: organization.name, standing: 'runs', until: '2026-11-01T00:00:00Z' }] }
  if (path === '/billing' || path === '/billing/refresh') return { plan: { id: 'pro', name: 'Pro' }, offers: [], status: 'active', hasCustomer: true, seats: 2,
    period: 'month', people: 2, invited: 0, extraAgents: 0, seatAmount: 2000, agentAmount: 100, paidUntil: '2026-11-01T00:00:00Z' }
  if (path === '/stats') return { summary: { tasksCompleted: 12, tasksScheduled: 1, messages: 45, manualApprovals: 3, autoApprovals: 5, denies: 1 }, workspaces: empty ? [] : [{ workspaceId: 'w0', name: 'Observatory', tasksCompleted: 12, messages: 45 }] }
  return { invitations: [], events: [], workflows: [], messages: [], people: [], accounts: [] }
}
