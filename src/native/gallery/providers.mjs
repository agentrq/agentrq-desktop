// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Run the pinned registry and role guard against the intercepted server responses.
// Match Vue objects by identity, even when a production build minifies their names.
import { onAddOns, accountSettingsTabs, workspaceSettingsTabs, workspaceTextNotices } from './src/addons.js'
import OrganizationPanel from './addons/authn/components/OrganizationPanel.vue'
import BillingPanel from './addons/stripe/components/BillingPanel.vue'
import TeamSharingTab from './addons/teams/components/TeamSharingTab.vue'
import TeamTextNotice from './addons/teams/components/TeamTextNotice.vue'
import WebhooksTab from './addons/webhook/components/WebhooksTab.vue'

const ids = new Map([
  [OrganizationPanel, 'ORG002'], [BillingPanel, 'B002'], [TeamSharingTab, 'TM012'],
  [WebhooksTab, 'WH006'], [TeamTextNotice, 'TM018'],
])

export async function resolveProviders() {
  const enabled = await onAddOns()
  const stripe = enabled.find(item => item.name === 'stripe')
  if (stripe) await stripe.shell.landing({ path: '/settings', query: {} })
  const tabs = list => list.map(tab => ({ id: ids.get(tab.component), tab: tab.id }))
  const notices = workspaceTextNotices(enabled).map(component => ({ id: ids.get(component) }))
  return {
    DY019: tabs(accountSettingsTabs(enabled)),
    DY030: tabs(workspaceSettingsTabs(enabled)),
    DY028: notices,
    DY029: notices,
  }
}
