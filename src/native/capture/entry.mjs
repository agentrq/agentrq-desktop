// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { createApp, h } from 'vue'
import { createMemoryHistory } from 'vue-router'
import { createAgentRQApp } from './src/app.js'
import { useWorkspaceStore } from './src/stores/workspaceStore.js'
import { spaces, tasks, overview } from './data.mjs'

const components = import.meta.glob([
  './src/components/{Sidebar*,TaskRow,TextFile,MaintenancePage,DeleteModal}.vue',
  './src/views/AnalyticsView.vue', './src/utils/maintenance.js',
  '../../agentrq-pro/stripe/frontend/components/{BillingPanel,DeletionDialog}.vue',
  '../../agentrq-pro/stripe/frontend/views/{BillingView,NoPlanView}.vue',
  '../../agentrq-pro/teams/frontend/components/TeamSidebar.vue',
  '../../agentrq-pro/authn/frontend/components/OrganizationPanel.vue',
])
const load = file => Object.entries(components).find(([key]) => key.endsWith('/' + file))[1]()
const { route, isolated, state, kind, os } = window.sample
document.documentElement.classList.toggle("dark", window.sample.theme === "dark")
const history = createMemoryHistory()
history.push(route)
const { app, router, pinia } = createAgentRQApp({ history, platform: 'desktop', os })
window.router = router
await router.isReady()
if (state === 'maintenance') {
  const { maintenance } = await load('maintenance.js')
  maintenance.value = { message: 'Updating the archive.\nPlease keep this window open.', endsAt: '2026-10-14T12:45:00Z' }
}
if (!isolated) {
  app.mount('#app')
} else {
  const store = useWorkspaceStore(pinia)
  await store.fetchWorkspaces()
  const empty = state === 'empty'
  const props = {
    SidebarWorkspaces: { workspaces: empty ? [] : spaces, overview: new Map(overview.map(row => [row.workspaceId, row])) },
    SidebarTaskMark: { tone: 'blocked' },
    SidebarTaskRow: { task: tasks[1].title, to: route, name: spaces[1].name, tone: 'stalled', queued: 2, first: true, last: true },
    SidebarWorkspaceRow: { name: spaces[0].name, to: route, queued: 2, working: 1, of: 5 },
    TaskRow: { task: tasks[1], workspace: spaces[1].name, wide: innerWidth >= 1024, owner: tasks[1].owner },
    TextFile: { src: '/api/files/' + kind, kind, class: 'h-full' },
    DeleteModal: { show: true, title: 'Delete your account?', confirmText: 'DELETE ALL MY DATA', confirmLabel: 'Delete my account' },
  }
  props.DeletionDialog = props.DeleteModal
  const component = (await load(isolated + '.vue')).default
  const root = document.querySelector('#app')
  root.className = 'h-screen bg-white dark:bg-zinc-900 text-gray-900 dark:text-zinc-100'
  if (isolated.includes('Sidebar')) root.className += ' w-64 p-2 bg-zinc-100 dark:bg-zinc-950'
  createApp({ render: () => h(component, props[isolated]) }).use(pinia).use(router).mount(root)
}
window.ready = true
