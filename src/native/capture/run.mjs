// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { strict as assert } from 'node:assert'
import { readFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join, resolve } from 'node:path'
import { createRequire } from 'node:module'
import { cases, widths, scales, themes } from './cases.mjs'
import { open } from './browser.mjs'
import { attachments } from './data.mjs'

const base = resolve(process.argv[2])
const identities = JSON.parse(readFileSync(join(base, 'sources.json')))
const playwright = createRequire(join(base, 'package.json'))('playwright')
const engine = process.platform === 'win32' ? 'chromium' : 'webkit'
const browser = await playwright[engine].launch()
const only = process.env.ONLY && new RegExp(process.env.ONLY)
const test = id => '[data-test="' + id + '"]'

async function exercise(page, sample, log) {
  // Measure and shoot the same frame. Playwright's screenshot option alone
  // fast-forwards transitions only after we have already measured the DOM.
  await page.addStyleTag({ content: `
    *, *::before, *::after {
      transition: none !important;
      animation: none !important;
      scroll-behavior: auto !important;
    }
  ` })
  const { name, isolated, target, kind } = sample
  if (!isolated && /^(workspace|filtered|threshold|fork-|team|archive|no-archive)/.test(name)) {
    const expand = page.locator('[title="Expand sidebar"]')
    if (await expand.isVisible()) await expand.click()
  }
  const get = id => page.locator(test(id)).first()
  const key = async k => {
    await page.keyboard.press(k)
    log.keys.push(k)
  }
  if (name === 'archive') {
    await get('sidebar-archived-toggle').focus()
    await key('Enter')
  }
  if (sample.retry) await get('billing-retry').click()
  if (sample.dialog && !isolated) await get('delete-' + sample.dialog).click()
  // A hover on the opener can remain visible through the modal backdrop.
  if (sample.dialog) await page.mouse.move(0, 0)
  if (name.startsWith('fork-')) {
    const fork = page.locator('[aria-label="Observatory-north actions"]').first()
    await fork.focus()
    await key('Shift+F10')
    await page.getByText('New task', { exact: true }).last().waitFor()
    if (name === 'fork-new') await key('Enter')
  }
  if (kind) {
    if (!isolated) {
      const file = attachments.find(a => a.id === kind)
      await page.locator('[title="' + file.filename + '"]').first().click()
    }
    await page.locator(test('text-file') + '[aria-busy=false]').waitFor()
    if (sample.source) {
      await get('text-view-preview').locator('input').focus()
      await key('ArrowRight')
    }
    if (kind === 'text') assert.equal(await get('text-view-source').count(), 0)
    if (kind === 'csv' && !sample.source) assert.equal(await page.locator('tbody tr').count(), 3)
  }
  const el = target.includes(' ') || target === 'Observatory'
    ? page.getByText(target, { exact: true }).last() : get(target)
  await el.waitFor()
  if (name === 'row') await el.hover()
  if (name === 'no-archive') assert.equal(await get('sidebar-archived').count(), 0)
  if (name === 'workspace' && sample.track === 'preview') {
    await page.locator('[data-tone=stalled]').first().waitFor()
  }
  if (target === 'confirm-text') {
    await el.focus()
    assert.ok(await page.locator('button:disabled:visible').count())
    assert.equal(!!await get('deletion-now').count(), sample.state === 'stripe')
  }
  if (sample.board) {
    const path = sample.width < 1024 ? '/tasks/active' : '/kanban'
    assert.equal(await page.evaluate(() => window.router.currentRoute.value.fullPath), path + '?source=survey')
  }
  if (name === 'fork-new') {
    assert.equal(await el.getAttribute('aria-label'), 'Goes to north')
    assert.equal(await page.evaluate(() => window.router.currentRoute.value.fullPath), '/workspaces/w0/tasks/new?fork=w1')
  }
  await page.evaluate(() => document.fonts.ready)
  await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done()))))
  const body = await page.locator('body').innerText()
  assert.doesNotMatch(body, /NaN|undefined|Invalid Date/)
  assert.deepEqual(log.errors, [])
  return el
}

function measure() {
  const visible = [...document.querySelectorAll('[data-test], h1, p, button, [role=document], pre, td, .truncate')]
    .filter(el => el.getClientRects().length)
  return {
    route: window.router.currentRoute.value.fullPath,
    focus: document.activeElement.outerHTML.split('>')[0].slice(0, 180),
    dark: document.documentElement.classList.contains('dark'),
    dpr: devicePixelRatio,
    elements: visible.map(el => {
      const { x, y, width, height } = el.getBoundingClientRect()
      const lines = []
      for (const node of el.childNodes) {
        if (node.nodeType !== Node.TEXT_NODE || !node.textContent.trim()) continue
        const range = document.createRange()
        let last
        for (let i = 0; i < node.length; i++) {
          range.setStart(node, i)
          range.setEnd(node, i + 1)
          const top = range.getBoundingClientRect().top
          if (top !== last) lines.push(i)
          last = top
        }
      }
      return { id: el.dataset.test || el.tagName, x, y, width, height, lines, clipped: el.scrollWidth > el.clientWidth }
    }),
  }
}

async function capture(sample) {
  const { track, name, isolated, width, theme, scale } = sample
  const dir = join(base, 'evidence', track, isolated ? 'isolated' : 'screen', [width, theme, scale].join('-'))
  mkdirSync(dir, { recursive: true })
  const file = join(dir, name)
  if (process.env.RESUME && existsSync(file + '.json')) return
  const page = await browser.newPage({
    viewport: { width, height: 800 }, deviceScaleFactor: scale, locale: 'en-US',
    timezoneId: 'UTC', colorScheme: theme, serviceWorkers: 'block',
  })
  try {
    const log = await open(page, join(base, track, 'src/agentrq/frontend/dist'), sample)
    const el = await exercise(page, sample, log)
    let png
    // A newly visible scrollbar can move centered text. Retake both the
    // measurements and the image if layout changed across the screenshot.
    for (let attempt = 0; attempt < 3; attempt++) {
      log.bounds = await el.boundingBox()
      log.accessibility = await page.locator('body').ariaSnapshot()
      Object.assign(log, await page.evaluate(measure))
      png = await page.screenshot({ animations: 'disabled', caret: 'hide' })
      if (JSON.stringify(await el.boundingBox()) === JSON.stringify(log.bounds)) break
      png = null
    }
    assert.ok(png, 'Unstable capture bounds')
    assert.equal(log.dark, theme === 'dark')
    assert.deepEqual(log.errors, [])
    if (!isolated && name === 'workspace') {
      // The expanded column can reserve a scrollbar when Archived appears.
      log.gutter = await el.evaluate(row => {
        const scroller = row.closest('.overflow-y-auto')
        return scroller.offsetWidth - scroller.clientWidth
      })
      assert.equal(log.bounds.width + log.gutter, 224)
    }
    assert.equal(png.readUInt32BE(16), Math.round(width * scale))
    writeFileSync(file + '.png', png)
    writeFileSync(file + '.json', JSON.stringify({
      sample, revisions: identities[track], ...log, engine, browser: browser.version(), platform: process.platform,
      sha256: createHash('sha256').update(png).digest('hex'),
    }))
  } catch (err) {
    process.exitCode = 1
    console.error(file, err.message.slice(0, 290), await page.evaluate(() => document.body.innerText.slice(-110)))
  } finally {
    await page.close()
  }
}

try {
  for (const track of ['pins', 'preview']) {
    for (const isolated of [true, false]) {
      const jobs = []
      for (const row of cases(track)) {
        if (!!row.isolated !== isolated || (only && !only.test(track + '/' + row.name))) continue
        for (const width of widths) for (const theme of themes) for (const scale of scales) {
          if (process.env.SMOKE && (width !== +process.env.SMOKE || theme !== 'light' || scale !== 1)) continue
          jobs.push({ ...row, track, width, theme, scale })
        }
      }
      console.log(track, isolated ? 'isolated' : 'screen', jobs.length)
      await Promise.all(Array.from({ length: Number(process.env.WORKERS || 4) }, async () => {
        while (jobs.length) await capture(jobs.shift())
      }))
    }
  }
} finally {
  await browser.close()
}
