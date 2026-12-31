// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { open } from './browser.mjs'

const base = resolve(process.argv[2])
const versions = JSON.parse(readFileSync(join(base, 'sources.json')))
const playwright = createRequire(join(base, 'package.json'))('playwright')
const engine = process.platform === 'win32' ? 'chromium' : 'webkit'
const browser = await playwright[engine].launch()

async function record(track, theme, panel) {
  const dir = join(base, 'evidence', track, 'motion')
  mkdirSync(dir, { recursive: true })
  const size = { width: 1440, height: 800 }
  const page = await browser.newPage({
    viewport: size, deviceScaleFactor: 1, locale: 'en-US', timezoneId: 'UTC',
    colorScheme: theme, recordVideo: { dir: join(base, 'video'), size },
  })
  const sample = { theme, panel, route: panel ? '/tasks/active' : '/workspaces/w0/tasks/t0' }
  const log = await open(page, join(base, track, 'src/agentrq/frontend/dist'), sample)
  const pause = () => page.waitForTimeout(550)
  if (panel) {
    const handle = page.locator('[data-side-panel-handle]')
    await handle.waitFor()
    await pause()
    const { x, y, height } = await handle.boundingBox()
    const width = async () => (await page.locator('[data-side-panel]').boundingBox()).width
    log.start = await width()
    await page.mouse.move(x + 5, y + height / 2)
    await page.mouse.down()
    await page.mouse.move(x - 160, y + height / 2, { steps: 30 })
    log.middle = await width()
    await page.mouse.move(x + 40, y + height / 2, { steps: 30 })
    await page.mouse.up()
    await pause()
    log.end = await width()
    assert.ok(log.middle > log.start && log.end < log.start)
  } else {
    await page.locator('[title="readings.md"]').first().click()
    const doc = page.locator('[data-test=text-file]')
    await doc.focus()
    await pause()
    await page.keyboard.press('PageDown')
    await pause()
    log.scroll = await doc.evaluate(el => el.scrollTop)
    assert.ok(log.scroll > 0)
    await page.locator('[data-test=text-view-preview] input').focus()
    await page.keyboard.press('ArrowRight')
    await page.locator('[data-test=text-source]').waitFor()
    await pause()
    assert.equal(await doc.evaluate(el => el.scrollTop), 0)
    await page.keyboard.press('Escape')
    await doc.waitFor({ state: 'hidden' })
    log.keys = ['PageDown', 'ArrowRight', 'Escape']
    await pause()
  }
  const video = page.video()
  await page.close()
  const file = join(dir, (panel ? 'drag-' : 'scroll-') + theme)
  await video.saveAs(file + '.webm')
  assert.deepEqual(log.errors, [])
  writeFileSync(file + '.json', JSON.stringify({
    ...log, sample, size, scale: 1, revisions: versions[track], engine, platform: process.platform,
    sha256: createHash('sha256').update(readFileSync(file + '.webm')).digest('hex'),
  }))
}

try {
  for (const theme of ['light', 'dark']) {
    await record('pins', theme, true)
    await record('preview', theme, true)
    await record('preview', theme, false)
  }
} finally {
  await browser.close()
}
