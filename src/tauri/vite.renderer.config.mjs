// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// The Tauri renderer is the desktop renderer: these are desktop/'s settings
// (vite.renderer.config.mjs there explains each one), with three differences.
// The entry installs the Tauri bridge before importing desktop's main.js, the
// target is the oldest WKWebView we run on rather than Chromium, and
// agentrq-pro's add-ons are built in (scripts/link-addons.mjs): the
// agentrqFromPro plugin, and src/agentrq-pro in the dev server's fs.allow.
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath, URL } from 'node:url'

import { drawersPlugin } from '../agentrq/frontend/drawers.vite.js'
import { agentrqFromPro } from './scripts/link-addons.mjs'

const resolvePath = (p) => fileURLToPath(new URL(p, import.meta.url))

const FRONTEND_SRC = resolvePath('../agentrq/frontend/src')
const FRONTEND_ROOT = resolvePath('../agentrq/frontend')
const FRONTEND_NODE_MODULES = resolvePath('../agentrq/frontend/node_modules')

const { version } = JSON.parse(
  await import('node:fs/promises').then((fs) => fs.readFile(resolvePath('./package.json'), 'utf-8'))
)

export default defineConfig({
  root: resolvePath('./src/renderer'),
  base: '/',
  publicDir: resolvePath('../agentrq/frontend/public'),
  define: {
    __APP_VERSION__: JSON.stringify(version),
  },
  resolve: {
    alias: [
      { find: '@app', replacement: FRONTEND_SRC },
      { find: 'virtual:pwa-register/vue', replacement: resolvePath('../agentrq/frontend/src/desktop/useDesktopUpdates.js') },
      { find: /^(vue|vue-router|pinia)$/, replacement: `${FRONTEND_NODE_MODULES}/$1` },
    ],
    dedupe: ['vue', 'vue-router', 'pinia'],
  },
  // Tailwind scans from `root`, which holds no classes: frontend/src/style.css
  // keeps the frontend in the scan with `@source './'`. drawersPlugin writes
  // the built-in math drawer into drawers/ beside the app, as desktop/ does.
  // agentrqFromPro: the add-ons agentrq-pro holds import AgentRQ through its own
  // agentrq, which is src/agentrq here (scripts/link-addons.mjs).
  plugins: [agentrqFromPro(resolvePath('../')), vue(), tailwindcss(), drawersPlugin()],
  optimizeDeps: {
    exclude: ['@huggingface/transformers'],
  },
  build: {
    outDir: resolvePath('./dist/renderer'),
    emptyOutDir: true,
    // WKWebView on macOS sets the floor, not Chromium.
    target: 'safari16',
  },
  server: {
    // Not desktop's 5174, so both shells can run in dev at once.
    port: 5175,
    strictPort: true,
    // Fetched by the app scheme handler in the Tauri process, not a browser tab.
    cors: true,
    fs: {
      // agentrq-pro: the add-ons' frontends, linked into the frontend (scripts/link-addons.mjs).
      allow: [resolvePath('./'), FRONTEND_ROOT, resolvePath('../agentrq/desktop/src/renderer'), resolvePath('../agentrq-pro')],
    },
  },
})
