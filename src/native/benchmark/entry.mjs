// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import './src/style.css'
import { nextTick } from 'vue'
import { createMemoryHistory } from 'vue-router'
import { createAgentRQApp } from './src/app.js'

window.phase = name => {
  performance.mark('state:' + name)
  nextTick(() => performance.mark('dom:' + name))
}
const history = createMemoryHistory()
history.push(window.sample.route)
const { app, router } = createAgentRQApp({ history, platform: 'desktop', os: window.sample.os })
window.router = router
router.afterEach(to => window.phase('route-' + to.fullPath))
await router.isReady()
app.config.globalProperties.benchPhase = window.phase
app.mount('#app')
