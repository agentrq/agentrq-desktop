// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { test, expect, vi } from 'vitest'
import { readFileSync, writeFileSync } from 'node:fs'
import { relative, resolve as resolvePath } from 'node:path'
import { SHORTCUTS } from '../agentrq/frontend/src/composables/useKeyboardShortcuts.js'
import { createToolCatalogue } from '../agentrq/frontend/src/webmcp/tools.js'
import { routes } from '../agentrq/frontend/src/app.js'
import { addOnsOn } from '../agentrq/frontend/src/addOnRegistry.js'
import { accountSettingsTabs, registeredAddOns, workspaceSettingsTabs } from '../agentrq/frontend/src/addons.js'

import { members } from '../agentrq/desktop/src/contract.js'
import { differences, frontend, nativeCalls } from './drift.mjs'

const server = vi.hoisted(() => ({ addons: [] }))
vi.mock('../agentrq/frontend/src/api.js', async original => ({
  ...(await original()), fetchUser: async () => server,
}))

const fixtures = new Map(readFileSync(import.meta.dirname + '/components.tsv', 'utf8')
  .trim().split('\n').map(row => {
    const [id, , path] = row.split('\t')
    return [path, id]
  }))

async function resolve(component) {
  const loaded = typeof component === 'function' ? await component() : component
  const target = loaded.default ?? loaded
  // The recovery page is also compiled for the role tests.
  const path = target.__file ? relative(resolvePath(import.meta.dirname, '..'), target.__file).replaceAll('\\', '/') : target
  expect(fixtures.has(path), String(path)).toBe(true)
  return fixtures.get(path)
}

const inScope = path => path !== '/extensions' && !path.startsWith('/extensions/')

test('native routes, requests and bridge members match both frontend pins', () => {
  const read = file => readFileSync(import.meta.dirname + '/' + file, 'utf8')
  // List the paths before loading components. A brand new view need not
  // have a fixture yet, and must not prevent the rest of the diagnostics.
  function paths(records, parent = '') {
    return records.flatMap(record => {
      const path = record.path.startsWith('/') ? record.path : parent + '/' + record.path
      return inScope(path) ? [path, ...paths(record.children ?? [], path)] : []
    })
  }
  const table = name => read(name + '.tsv').trimEnd().split(/\r?\n/).slice(1).map(line => line.split('\t'))
  const bridge = table('platform').filter(([line]) => line >= 154 && line <= 178)
    .flatMap(([, label]) => label.split(', '))
  const contract = members().map(([path]) => path).filter(path =>
    !path.startsWith('extensions.') && path !== 'sidePanel.pages')
  const drift = [
    ...differences('route', paths(routes), table('routes').map(([path]) => path)),
    ...differences('API', frontend(), nativeCalls(read('crates/client/src/routes.rs'))),
    ...differences('bridge', contract, bridge),
  ]
  expect(drift, drift.join('\n')).toEqual([])
})

test('all desktop paths, nested outlets and server gates match the review', async () => {
  const enabled = registeredAddOns().map(a => a.name)
  expect(enabled).toEqual(['authn', 'authz', 'limits', 'projects', 'stripe', 'teams', 'webhook'])
  const combinations = Array.from({ length: 2 ** enabled.length }, (_, mask) =>
    enabled.filter((_, bit) => mask & (1 << bit)))
  for (const addons of combinations) {
    const selected = addOnsOn({ addons })
    const tabs = [...accountSettingsTabs(selected), ...workspaceSettingsTabs(selected)]
    const expected = [
      ['authn', 'addon-authn-organization', 'ORG002'],
      ['stripe', 'addon-stripe-billing', 'B002'],
      ['teams', 'sharing', 'TM012'],
      ['webhook', 'addon-webhook-webhooks', 'WH006'],
    ].filter(([name]) => addons.includes(name)).map(([, id, fixture]) => [id, fixture])
    expect(tabs.map(tab => [tab.id, fixtures.get(tab.component)])).toEqual(expected)
  }
  const rows = ['path\tparent\toutlets\tadd-on\trequires\toff\tflags']
  async function visit(records, parent = '') {
    for (const record of records) {
      const path = record.path.startsWith('/') ? record.path : parent + '/' + record.path
      if (!inScope(path)) continue
      const { meta = {}, redirect, component, components = component ? { default: component } : {} } = record
      const targets = async addons => {
        server.addons = addons
        if (redirect) return '→ ' + (typeof redirect === 'function' ? redirect({ path }) : redirect)
        return (await Promise.all(Object.entries(components).map(async ([key, value]) =>
          key + '=' + await resolve(value)))).join(',')
      }
      const on = await targets(enabled)
      const off = await targets([])
      // An inner Projects guard can also sit inside a Teams wrapper.
      // Derive the required set by omission and verify every subset.
      const required = []
      if (meta.addOn) {
        for (const name of enabled) {
          if (await targets(enabled.filter(a => a !== name)) !== on) required.push(name)
        }
        for (const addons of combinations) {
          const allowed = required.every(name => addons.includes(name))
          expect(await targets(addons), path + ' enabled=' + addons).toBe(allowed ? on : off)
        }
      }
      const flags = Object.keys(meta).filter(key => key !== 'addOn' && meta[key])
      if (record.props?.signUp) flags.push('signUp')
      rows.push([path, parent || '-', on, meta.addOn || '-', required.join('+') || '-', on === off ? 'same' : off, flags.join(',') || '-'].join('\t'))
      await visit(record.children ?? [], path)
    }
  }
  await visit(routes)
  const file = import.meta.dirname + '/routes.tsv'
  const result = rows.join('\n') + '\n'
  if (!process.env.CI && process.env.RECORD_ROUTES === '1') writeFileSync(file, result)
  expect(result).toBe(readFileSync(file, 'utf8'))
})

test('the desktop help sheet includes scoped add-on bindings', () => {
  const keys = SHORTCUTS.map(({ scope, id, mod, key }) =>
    [scope, mod ? 'Cmd/Ctrl+' + key : key, id].join(' '))
  expect(keys).toEqual([
    'global Cmd/Ctrl+k find-task', 'global n new-task', 'global w switch-workspace',
    'global m switch-machine', 'global p open-pano', 'global ? show-help',
    'task c chat-view', 'task t trajectory-view', 'lists / search-list', 'lists c new-in-list',
    'projects c new-project', 'projects / focus-search', 'issues / search-issues',
    'issues c new-issue', 'issue s work-on-issue',
  ])
})

// Pro links Teams first. The desktop loads its bundled add-ons in
// alphabetical order. Compare the contract for every server selection.
test('desktop and Teams-first registration expose the same WebMCP tool schemas', () => {
  const desktop = registeredAddOns()
  const teams = desktop.find(a => a.name === 'teams')
  const pro = [teams, ...desktop.filter(a => a !== teams)]
  const schemas = addOns => createToolCatalogue({ api: {}, addOns })
    .map(({ name, inputSchema, annotations }) => ({ name, inputSchema, annotations }))
    .sort((a, b) => a.name.localeCompare(b.name))
  for (let mask = 0; mask < 2 ** desktop.length; mask++) {
    const user = { addons: desktop.filter((_, bit) => mask & (1 << bit)).map(a => a.name) }
    const tools = schemas(addOnsOn(user, desktop))
    expect(new Set(tools.map(t => t.name)).size).toBe(tools.length)
    expect(tools, user.addons.join(',')).toEqual(schemas(addOnsOn(user, pro)))
  }
})

test('the sidebar and toolbar use the pinned Analytics geometry', async () => {
  const { TOOLBAR_ICONS } = await import('../agentrq/frontend/src/utils/toolbarIcons.js')
  for (const file of ['ui/src/icons.rs', 'app/src/sidebar.rs']) {
    expect(readFileSync(import.meta.dirname + '/crates/' + file, 'utf8')).toContain('d="' + TOOLBAR_ICONS.analytics + '"')
  }
})
