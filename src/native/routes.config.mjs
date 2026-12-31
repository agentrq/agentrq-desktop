// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import { addOnNames, agentrqFromPro } from '../tauri/scripts/link-addons.mjs'

const src = fileURLToPath(new URL('../', import.meta.url))
const frontend = src + 'agentrq/frontend'
const names = addOnNames(src + 'agentrq-pro')
const vue = createRequire(frontend + '/package.json')('@vitejs/plugin-vue').default

const realComponents = /\/(ExtensionNode|ExtensionViewPanel|ModalShell|NoPlanView)\.vue$/

export default {
  root: src + 'native',
  test: {
    environment: 'jsdom',
    include: ['*.spec.mjs'],
    coverage: { include: ['observe.mjs'] },
  },
  resolve: { alias: [
    { find: /^(vue|vue-router|pinia)$/, replacement: frontend + '/node_modules/$1' },
    { find: '@app', replacement: frontend + '/src' },
  ] },
  plugins: [agentrqFromPro(src), vue({ include: realComponents }), {
    name: 'reference-routes',
    enforce: 'pre',
    load(id) {
      // Keep the real lazy loaders and guards. Resolve their targets to source paths.
      if (realComponents.test(id)) return
      if (id.endsWith('.vue')) return 'export default ' + JSON.stringify(id.slice(src.length))
    },
    transform(code, id) {
      if (id !== frontend + '/src/addons.js') return
      // Supply the same external modules as the desktop build without writing
      // links or generated files into either pin.
      const imports = names.map((name, i) =>
        'import a' + i + ' from ' + JSON.stringify(src + 'agentrq-pro/' + name + '/frontend/index.js'))
      return imports.join('\n') + '\n' + code.replace(/^const external = import.meta.glob\(.*$/m,
        'const external = { desktop: [' + names.map((_, i) => 'a' + i) + '] }')
    },
  }],
}
