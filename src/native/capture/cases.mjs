// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

export const widths = [800, 1023, 1024, 1440]
export const scales = [1, 1.5, 2]
export const themes = ['light', 'dark']

const active = '/tasks/active'
const team = '/teams/red/tasks/active?workspace=Observatory'
const organization = '/settings?tab=addon-authn-organization'
const account = '/settings?tab=danger'
const billing = '/settings?tab=addon-stripe-billing'

export function cases(track) {
  const preview = track === 'preview'
  const rows = []
  function add(name, route, target, options = {}) {
    rows.push({ name, route, target, state: 'populated', ...options })
  }
  function pair(name, component, route, target, options = {}) {
    add(name, route, target, { ...options, isolated: component })
    add(name, route, target, options)
  }
  pair('workspace', 'SidebarWorkspaces', active, 'sidebar-workspace')
  pair('team', 'TeamSidebar', team, preview ? 'team-member-task' : 'team-workspace')
  pair('team-empty', 'TeamSidebar', team, 'team-sidebar-empty', { state: 'empty' })
  pair('billing', 'BillingView', '/billing', 'billing-details')
  pair('panel', 'BillingPanel', billing, 'billing-details')
  pair('loading', 'BillingPanel', billing, 'settings-billing', { pending: '/billing' })
  pair('failure', 'BillingPanel', billing, 'billing-failed', { failure: '/billing' })
  pair('retry', 'BillingPanel', billing, 'billing-details', { failure: '/billing', retry: true })
  pair('organization', 'OrganizationPanel', organization, 'organization-name')
  pair('member', 'NoPlanView', '/no-plan', 'no-plan-page', { state: 'member' })
  for (const provider of preview ? ['core', 'stripe'] : ['core']) {
    const dialog = provider === 'core' ? 'DeleteModal' : 'DeletionDialog'
    pair(provider + '-account', dialog, account, 'confirm-text', { state: provider, dialog: 'account' })
    add(provider + '-organization', organization, 'confirm-text', { state: provider, dialog: 'organization' })
  }
  add('filtered', '/tasks/blocked', 'sidebar-workspace')
  if (preview) {
    add('threshold', '/?source=survey', 'sidebar-workspace', { board: true })
    add('empty', active, 'task-list', { state: 'empty' })
    add('no-archive', active, 'sidebar-workspace', { state: 'no-archive' })
    pair('archive', 'SidebarArchived', active, 'sidebar-archived-workspace')
    pair('maintenance', 'MaintenancePage', active, 'maintenance-message', { state: 'maintenance' })
    pair('analytics', 'AnalyticsView', '/analytics', 'By Workspace')
    add('mark', active, 'sidebar-mark', { isolated: 'SidebarTaskMark' })
    add('offline', active, 'sidebar-task', { isolated: 'SidebarTaskRow' })
    add('workspace-row', active, 'Observatory', { isolated: 'SidebarWorkspaceRow' })
    pair('row', 'TaskRow', active, 'task-workspace')
    add('fork-menu', active, 'New task')
    add('fork-new', active, 'fork-picker')
    add('lookup-failure', account, 'deletion-retry', { dialog: 'account', failure: '/billing/founded' })
    pair('semicolon', 'TextFile', '/workspaces/w0/tasks/t0', 'text-file', { kind: 'csv', state: 'semicolon' })
    for (const kind of ['markdown', 'csv', 'text']) {
      const path = '/workspaces/w0/tasks/t0'
      pair(kind, 'TextFile', path, 'text-file', { kind })
      if (kind !== 'text') pair(kind + '-source', 'TextFile', path, 'text-source', { kind, source: true })
    }
  }
  return rows.sort((a, b) => Number(!!b.isolated) - Number(!!a.isolated))
}
