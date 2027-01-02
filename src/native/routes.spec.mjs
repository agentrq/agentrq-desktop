// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { afterAll, beforeAll, describe, test, expect, vi } from 'vitest'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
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
    ...differences('API', frontend(), readdirSync(import.meta.dirname + '/crates/client/src/routes')
      .filter(name => name.endsWith('.rs'))
      .flatMap(name => nativeCalls(read('crates/client/src/routes/' + name)))),
    ...differences('bridge', contract, bridge),
  ]
  // The disclosure ships before the paired release. Require exactly this
  // native addition on the old pin and zero differences on every later one.
  const addonPin = execFileSync('git', ['rev-parse', 'HEAD'], {
    cwd: import.meta.dirname + '/../agentrq-pro', encoding: 'utf8',
  }).trim()
  const expected = addonPin === '37949888938f79ace3c5c1f9109fb5d89a55681f'
    ? ['- API GET /api/v1/public/addons/stripe/emails teamEmailsOffered']
    : []
  expect(drift, drift.join('\n')).toEqual(expected)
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

describe('crates/ui/build.rs', () => {
  const ui = resolvePath(import.meta.dirname, 'crates/ui')
  let temp, build

  // A cold compiler on a hosted runner can use up the entire icon test budget.
  // Time it separately, with a process timeout since rustc runs synchronously.
  beforeAll(() => {
    temp = mkdtempSync(resolvePath(tmpdir(), 'native-icons-'))
    build = resolvePath(temp, process.platform === 'win32' ? 'icons.exe' : 'icons')
    const start = performance.now()
    execFileSync('rustc', ['--edition=2024', 'build.rs', '-o', build], { cwd: ui, timeout: 60_000 })
    if (process.env.CI) process.stdout.write(`Compiled UI icon generator in ${Math.round(performance.now() - start)} ms\n`)
  }, 90_000)

  afterAll(() => {
    if (temp) rmSync(temp, { recursive: true, force: true })
  })

  test('the UI build emits the pinned icons and names a missing path', async () => {
    const { TOOLBAR_ICONS } = await import('../agentrq/frontend/src/utils/toolbarIcons.js')
    const { MACHINE_ICON, WORKSPACE_ICON, WAITING_ICON } = await import('../agentrq/frontend/src/utils/icons.js')
    const pin = resolvePath(import.meta.dirname, '../agentrq/frontend/src')
    const toolbar = 'utils/toolbarIcons.js'
    const shared = 'utils/icons.js'
    const settings = 'views/WorkspaceSettingsView.vue'
    const tabs = readFileSync(resolvePath(pin, settings), 'utf8')
    const slack = tabs.match(/id: 'slack'.*?<path d="([^"]+)"/)?.[1]
    const expected = { ...TOOLBAR_ICONS, MACHINE_ICON, WORKSPACE_ICON, WAITING_ICON, slack }

    // The sidebar still draws the same bars with a thinner stroke.
    const sidebar = readFileSync(resolvePath(ui, '../app/src/sidebar.rs'), 'utf8')
    expect(sidebar).toContain('d="' + TOOLBAR_ICONS.analytics + '"')

    const out = resolvePath(temp, 'out')
    const env = { ...process.env, OUT_DIR: out }
    mkdirSync(out)
    execFileSync(build, [], { cwd: ui, env })
    expect(readdirSync(out).sort()).toEqual(Object.keys(expected).sort())
    for (const [name, path] of Object.entries(expected)) {
      expect(path, name).toBeTruthy()
      expect(readFileSync(resolvePath(out, name), 'utf8'), name).toContain('d="' + path + '"')
    }

    // Mirror just the three inputs. Never rename an export in the checkout.
    const cwd = resolvePath(temp, 'native/crates/ui')
    mkdirSync(cwd, { recursive: true })
    const copies = new Map()
    for (const file of [toolbar, shared, settings]) {
      const src = readFileSync(resolvePath(pin, file), 'utf8')
      const dest = resolvePath(temp, 'agentrq/frontend/src', file)
      mkdirSync(resolvePath(dest, '..'), { recursive: true })
      writeFileSync(dest, src)
      copies.set(file, { dest, src })
    }
    execFileSync(build, [], { cwd, env })
    for (const name of Object.keys(expected)) {
      const file = name === 'slack' ? settings : name in TOOLBAR_ICONS ? toolbar : shared
      const { dest, src } = copies.get(file)
      const key = file === settings ? "id: 'slack'" : file === toolbar ? name + ':' : 'export const ' + name + ' ='
      writeFileSync(dest, src.replace(key, 'renamed'))
      const result = spawnSync(build, [], { cwd, env, encoding: 'utf8' })
      writeFileSync(dest, src)
      expect(result.status, name).not.toBe(0)
      expect(result.stderr, name).toContain('missing SVG path ' + name)
    }
    const { dest, src } = copies.get(toolbar)
    writeFileSync(dest, src.replace(TOOLBAR_ICONS.analytics, 'M1 2!'))
    const invalid = spawnSync(build, [], { cwd, env, encoding: 'utf8' })
    expect(invalid.status).not.toBe(0)
    expect(invalid.stderr).toContain('invalid SVG path analytics')
  }, 30_000)
})
