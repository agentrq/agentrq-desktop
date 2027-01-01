// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { open } from '../capture/browser.mjs'
import { now } from '../capture/data.mjs'
import { compare } from './compare.mjs'

const base = resolve(process.argv[2])
const binary = resolve(process.argv[3])
const output = join(base, 'evidence')
mkdirSync(output)
const engine = process.platform === 'win32' ? 'chromium' : 'webkit'
const require = createRequire(join(base, 'package.json'))
const font = join(base, 'faces')
const woff = join(base, 'pins/src/agentrq/frontend/node_modules',
  '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2')
execFileSync(process.env.PYTHON ?? 'python3', [fileURLToPath(new URL('fonts.py', import.meta.url)),
  woff, font])
const browser = await require('playwright')[engine].launch()
const pins = JSON.parse(readFileSync(join(base, 'pins.json')))
const cases = []
const viewport = { width: 192, height: 96 }

function fixture(state) {
  if (['off', 'on'].includes(state)) {
    return { specimen: 'C125', ids: ['F020', 'F021', 'C125'], label: 'Notifications', checked: state === 'on' }
  }
  if (['horizontal', 'vertical'].includes(state)) {
    return { specimen: 'A009', ids: ['A009', 'DY018', 'A014'], label: 'Divider' }
  }
  const size = { form: 'F001', chat: 'F002', compact: 'F003', readonly: 'F001' }[state]
  const ids = ['C046', 'SL010', 'SL011', size, 'F004', 'F006', 'F007']
  if (state === 'readonly') ids.push('F005')
  return { specimen: 'C046', ids, label: 'Workspace', value: 'Observatory', description: 'Local folder' }
}

async function inspect(page, sample) {
  const { specimen, label, state } = sample
  if (specimen === 'A009') {
    const rule = page.getByRole('separator')
    assert.equal(await rule.getAttribute('data-test'), 'a2ui-divider')
    const bounds = await rule.boundingBox()
    if (state === 'vertical') assert.deepEqual(bounds, { x: 24, y: 24, width: 1, height: 48 })
    else {
      assert.equal(bounds.width, 144)
      assert.ok(bounds.height > 0 && bounds.height <= 1)
      assert.equal(bounds.y, 28)
    }
    return [bounds]
  }
  if (specimen === 'C046') {
    const input = page.getByRole('textbox', { name: label })
    assert.equal(await input.inputValue(), sample.value)
    assert.equal(await input.evaluate(el => el.readOnly), state === 'readonly')
    assert.equal(await input.evaluate(el =>
      document.getElementById(el.getAttribute('aria-describedby')).textContent), sample.description)
    const bounds = await input.boundingBox()
    assert.equal(bounds.width, 160)
    const height = { chat: 32, compact: 36 }[state] ?? 42
    assert.ok(Math.abs(bounds.height - height) < 1)
    return [await page.locator('label').boundingBox(), bounds, await page.locator('p').boundingBox()]
  }
  const button = page.getByRole('switch', { name: label, checked: sample.checked })
  const geometry = [await button.boundingBox(), await button.locator('span').boundingBox()]
  assert.deepEqual(geometry[0], { x: 74, y: 36, width: 44, height: 24 })
  const knob = geometry[1]
  assert.equal(knob.width, 16)
  assert.equal(knob.height, 16)
  assert.ok(Math.abs(knob.x - (sample.checked ? 98 : 78)) < 0.5 && Math.abs(knob.y - 40) < 0.5)
  return geometry
}

async function providerCases() {
  const cases = []
  const all = ['authn', 'stripe', 'teams', 'webhook']
  for (const [state, addons] of [['admin', all], ['member', all], ['none', []],
    ['sharing', ['teams']], ['webhooks', ['webhook']]]) {
    const page = await browser.newPage({ viewport })
    const sample = { specimen: 'providers', state, addons, theme: 'light', clock: now, viewport }
    const log = await open(page, join(base, 'pins/src/agentrq/frontend/dist'), sample)
    assert.deepEqual(log.errors, [])
    const resolved = await page.evaluate(() => window.providers)
    const account = addons.includes('authn') ? [{ id: 'ORG002', tab: 'addon-authn-organization' }] : []
    if (state === 'admin') account.push({ id: 'B002', tab: 'addon-stripe-billing' })
    const workspace = []
    const notice = []
    if (addons.includes('teams')) {
      workspace.push({ id: 'TM012', tab: 'sharing' })
      notice.push({ id: 'TM018' })
    }
    if (addons.includes('webhook')) workspace.push({ id: 'WH006', tab: 'addon-webhook-webhooks' })
    assert.deepEqual(resolved, { DY019: account, DY030: workspace, DY028: notice, DY029: notice })
    const requests = log.responses.map(r => r.path).sort()
    assert.deepEqual(requests, addons.includes('stripe') ? ['/auth/user', '/organizations'] : ['/auth/user'])
    cases.push({ sample, requests, resolved })
    await page.close()
  }
  return cases
}

async function render(theme, state, scale) {
  const { ids, ...content } = fixture(state)
  const sample = { theme, dark: theme === 'dark', state, ...content,
    viewport, scale, clock: now, focus: null, pointer: [0, 0] }
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale, reducedMotion: 'reduce' })
  const log = await open(page, join(base, 'pins/src/agentrq/frontend/dist'), sample)
  await page.mouse.move(...sample.pointer)
  assert.equal(await page.evaluate(() => document.activeElement === document.body), true)
  const geometry = await inspect(page, sample)
  const key = [theme, state, scale].join('-')
  const paths = ['reference', 'native', 'diff'].map(type => key + '-' + type + '.png')
  await page.screenshot({ path: join(output, paths[0]), animations: 'disabled' })
  let tabFocused
  if (sample.specimen === 'C125') {
    const button = page.getByRole('switch', { name: sample.label })
    await page.keyboard.press('Tab')
    // macOS keyboard navigation preferences can skip buttons on Tab.
    // Record traversal independently from activation on the focused switch.
    tabFocused = await button.evaluate(el => el === document.activeElement)
    if (!tabFocused) await button.focus()
    for (const key of ['Space', 'Enter']) {
      await page.keyboard.press(key)
      const checked = key === 'Space' ? !sample.checked : sample.checked
      await page.getByRole('switch', { name: sample.label, checked }).waitFor()
    }
  }
  assert.deepEqual(log.errors, [])
  const args = sample.specimen === 'C046' ? [font, sample.label, sample.value, sample.description] : []
  execFileSync(binary, [join(output, paths[1]), theme, state, String(scale), ...args], { timeout: 60000 })
  const pair = paths.slice(0, 2).map(path => 'data:image/png;base64,' + readFileSync(join(output, path), 'base64'))
  const width = viewport.width * scale, height = viewport.height * scale
  const { image, ...diff } = await page.evaluate(compare, { pair, width, height })
  writeFileSync(join(output, paths[2]), Buffer.from(image, 'base64'))
  const hashes = paths.map(path => createHash('sha256').update(readFileSync(join(output, path))).digest('hex'))
  cases.push({ ids, key, sample, tabFocused, geometry, width, height, paths, hashes, ...diff })
  console.log(key, diff)
  await page.close()
}

try {
  for (const theme of ['light', 'dark']) for (const state of ['off', 'on', 'horizontal', 'vertical', 'form', 'chat', 'compact', 'readonly']) {
    for (const scale of [1, 1.5, 2]) await render(theme, state, scale)
  }
  writeFileSync(join(output, 'results.json'), JSON.stringify({
    pins, providerCases: await providerCases(),
    interWoff2: createHash('sha256').update(readFileSync(woff)).digest('hex'),
    softwareICD: process.env.VK_DRIVER_FILES?.split(/[\\/]/).pop(),
    os: process.platform, arch: process.arch, engine, version: browser.version(), cases,
  }, null, 2))
} finally {
  await browser.close()
}
