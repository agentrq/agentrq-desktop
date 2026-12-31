// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { open } from '../capture/browser.mjs'
import { now } from '../capture/data.mjs'
import { compare } from './compare.mjs'

const base = resolve(process.argv[2])
const binary = resolve(process.argv[3])
const output = join(base, 'evidence')
mkdirSync(output)
const engine = process.platform === 'win32' ? 'chromium' : 'webkit'
const browser = await createRequire(join(base, 'package.json'))('playwright')[engine].launch()
const pins = JSON.parse(readFileSync(join(base, 'pins.json')))
const cases = []
const viewport = { width: 192, height: 96 }

async function render(theme, state, scale) {
  const sample = { theme, dark: theme === 'dark', checked: state === 'on', label: 'Notifications',
    viewport, scale, clock: now, focus: null, pointer: [0, 0] }
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale, reducedMotion: 'reduce' })
  const log = await open(page, join(base, 'pins/src/agentrq/frontend/dist'), sample)
  await page.mouse.move(...sample.pointer)
  const button = page.getByRole('switch', { name: sample.label, checked: sample.checked })
  assert.equal(await button.count(), 1)
  assert.equal(await page.evaluate(() => document.activeElement === document.body), true)
  const geometry = [await button.boundingBox(), await button.locator('span').boundingBox()]
  assert.deepEqual(geometry[0], { x: 74, y: 36, width: 44, height: 24 })
  // WebKit snaps the one-pixel border down at fractional scale.
  const knob = geometry[1]
  assert.equal(knob.width, 16)
  assert.equal(knob.height, 16)
  assert.ok(Math.abs(knob.x - (sample.checked ? 98 : 78)) < 0.5 && Math.abs(knob.y - 40) < 0.5)
  const key = [theme, state, scale].join('-')
  const paths = ['reference', 'native', 'diff'].map(type => key + '-' + type + '.png')
  await page.screenshot({ path: join(output, paths[0]), animations: 'disabled' })
  await page.keyboard.press('Tab')
  // macOS keyboard navigation preferences can skip buttons on Tab.
  // Record traversal independently from activation on the focused switch.
  const tabFocused = await button.evaluate(el => el === document.activeElement)
  if (!tabFocused) await button.focus()
  for (const key of ['Space', 'Enter']) {
    await page.keyboard.press(key)
    const checked = key === 'Space' ? !sample.checked : sample.checked
    await page.getByRole('switch', { name: sample.label, checked }).waitFor()
  }
  assert.deepEqual(log.errors, [])
  execFileSync(binary, [join(output, paths[1]), theme, state, String(scale)], { timeout: 60000 })
  const pair = paths.slice(0, 2).map(path => 'data:image/png;base64,' + readFileSync(join(output, path), 'base64'))
  const width = viewport.width * scale, height = viewport.height * scale
  const { image, ...diff } = await page.evaluate(compare, { pair, width, height })
  writeFileSync(join(output, paths[2]), Buffer.from(image, 'base64'))
  const hashes = paths.map(path => createHash('sha256').update(readFileSync(join(output, path))).digest('hex'))
  cases.push({ ids: ['F020', 'F021', 'C125'], key, sample, tabFocused, geometry, width, height, paths, hashes, ...diff })
  console.log(key, diff)
  await page.close()
}

try {
  for (const theme of ['light', 'dark']) for (const state of ['off', 'on']) {
    for (const scale of [1, 1.5, 2]) await render(theme, state, scale)
  }
  writeFileSync(join(output, 'results.json'), JSON.stringify({
    pins,
    softwareICD: process.env.VK_DRIVER_FILES?.split(/[\\/]/).pop(),
    os: process.platform, arch: process.arch, engine, version: browser.version(), cases,
  }, null, 2))
} finally {
  await browser.close()
}
