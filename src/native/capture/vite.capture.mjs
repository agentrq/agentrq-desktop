// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { agentrqFromPro } from "./link-addons.mjs"
import { resolve } from "node:path"
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { drawersPlugin } from './drawers.vite.js'
import pkg from './package.json' with { type: 'json' }

export default {
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  plugins: [agentrqFromPro(resolve('../..')), vue(), tailwindcss(), drawersPlugin()],
  resolve: {
    alias: { 'virtual:pwa-register/vue': resolve('stubs/pwa-register.js') },
    dedupe: ['vue', 'pinia', 'vue-router'],
  },
}
