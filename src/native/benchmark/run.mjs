// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { cpus, release } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { gzipSync } from 'node:zlib'
import { forks, serve } from './replay.mjs'
import { instrument, monitor, snapshot, trace } from './trace.mjs'

const [folder, track, mode = 'smoke', engine = 'chromium'] = process.argv.slice(2)
const base = resolve(folder)
const source = JSON.parse(readFileSync(join(base, 'sources.json')))[track]
assert.ok(source && ['smoke', 'starts', 'passes', 'routes', 'control'].includes(mode))
const playwright = createRequire(join(base, 'package.json'))('playwright')
const out = join(base, 'results', [track, engine, mode].join('-'))
mkdirSync(join(base, 'results'), { recursive: true })
// A failed replay must never pick up samples left by a previous attempt.
mkdirSync(out)
const short = mode === 'control'
const server = await serve(join(base, track, 'src/agentrq/frontend/dist'), short)
const viewport = { width: 1024, height: 800 }
const browser = await playwright[engine].launch()
const model = cpus()[0].model
const hardware = { os: process.platform, arch: process.arch, kernel: release(),
  cpu: model === 'unknown' ? process.env.BENCH_CPU || model : model,
  engine, version: browser.version(), viewport, scale: 1, headless: true }
const save = (id, record) => {
  writeFileSync(join(out, id + '.json.gz'), gzipSync(JSON.stringify({ source, hardware, ...record })))
  console.log(id, record.marks.length, 'marks', record.deliveries.length, 'events')
}

async function open(sample) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: 1, colorScheme: 'light',
    timezoneId: 'UTC', locale: 'en-US', reducedMotion: 'no-preference' })
  page.setDefaultTimeout(90000)
  page.warnings = []
  page.on('pageerror', e => {
    if (e.message === 'ResizeObserver loop completed with undelivered notifications.') {
      page.warnings.push(e.message)
      console.warn(e.message)
    } else page.failure = e
  })
  page.on('console', m => { if (m.type() === 'error') console.warn(m.text().slice(0, 200)) })
  await page.addInitScript(instrument, { ...sample, os: process.platform })
  return page
}

async function record(page, id, sample, run) {
  const stop = engine === 'chromium' ? await trace(page) : () => null
  const finish = engine === 'chromium' ? await monitor(browser) : () => null
  const start = server.requests.length
  let result
  try {
    await page.goto(server.url, { waitUntil: 'domcontentloaded' })
    await page.waitForFunction(() => window.router?.currentRoute.value.matched.length)
    if (sample.panel) await page.frameLocator('iframe[src="/site"]').locator('h1').waitFor()
    const extra = await run()
    await sleep(200)
    const record = await page.evaluate(snapshot)
    if (page.failure) throw page.failure
    result = { ...sample, ...record, ...extra, warnings: page.warnings.splice(0), requests: server.requests.slice(start) }
  } catch (error) {
    console.error(await page.evaluate(() => [window.router?.currentRoute.value.fullPath,
      document.body.innerText.slice(0, 350), document.body.innerText.slice(-200)]).catch(() => null))
    throw error
  } finally {
    const processes = await finish()
    const events = await stop()
    if (result) save(id, { ...result, events, processes })
  }
}

const routeOf = page => page.evaluate(() => window.router.currentRoute.value.fullPath)
const row = (page, n) => page.getByText('Observation number ' + n, { exact: true }).last()
const shot = (page, id) => page.screenshot({ path: join(out, id + '.png') })
async function routes() {
  for (const kind of ['home', 'remember', 'workspace', 'team']) {
    const route = { home: '/', remember: '/', workspace: '/workspaces/w0', team: '/teams/red/tasks/active?workspace=Observatory' }[kind]
    const sample = { route, board: kind === 'remember', panel: false }
    const page = await open(sample)
    await record(page, kind, sample, async () => {
      const expected = sample.board ? '/kanban' : '/tasks/active'
      if (kind === 'team') {
        await expand(page)
        await page.locator('[data-test=team-workspace]').first().waitFor()
        if (track === 'preview') await page.locator('[data-test=team-member-task]').nth(1).waitFor()
      } else if (kind === 'workspace') {
        await page.locator('[data-test=workspace-status-dot]').waitFor()
        await row(page, 0).waitFor()
      } else {
        if (track !== 'preview') {
          await page.getByRole('heading', { name: 'Workspaces', exact: true }).waitFor()
          assert.equal(await routeOf(page), '/')
          await click(page, 'target', page.locator('[data-test=sidebar-tasks]'))
        }
        await row(page, 0).waitFor()
        assert.equal(await routeOf(page), expected)
      }
      await page.evaluate(() => performance.mark('ready'))
      return { landed: await routeOf(page) }
    })
    await shot(page, kind)
    await page.close()
  }
}

async function startup(panel, board, i) {
  const target = board ? '/kanban' : '/tasks/active'
  const route = track === 'preview' ? '/?bench=1' : target
  const sample = { panel, board, route }
  const page = await open(sample)
  for (const cache of ['cold', 'warm']) {
    const id = [board ? 'board' : 'list', panel ? 'open' : 'closed', cache, i].join('-')
    await record(page, id, sample, async () => {
      await row(page, 0).waitFor()
      const landed = await routeOf(page)
      assert.equal(landed, target + (track === 'preview' ? '?bench=1' : ''))
      const link = await page.locator('[data-test=sidebar-tasks]').getAttribute('href')
      assert.ok(link.endsWith(target), link)
      await page.evaluate(() => performance.mark('ready'))
      return { cache, landed, link }
    })
    if (!i && cache === 'warm') await shot(page, id)
  }
  await page.close()
}

async function click(page, action, locator) {
  await page.evaluate(name => { window.action = name }, action)
  await locator.click()
  await page.evaluate(() => { window.action = null })
}
async function expand(page) {
  const collapse = page.locator('[title="Collapse sidebar"]')
  if (await collapse.count()) {
    await collapse.click()
    await sleep(400)
  }
  await click(page, 'sidebar', page.locator('[title="Expand sidebar"]'))
  await sleep(400)
}

async function navigate(page, id, capture) {
  await row(page, 0).waitFor()
  await expand(page)
  const fold = page.locator('[data-test=sidebar-workspace] [aria-expanded]').first()
  await click(page, 'forks', fold)
  await page.waitForFunction(n => document.querySelectorAll('[data-test=sidebar-fork]').length === n, forks)
  if (capture) await shot(page, id + '-group')
  await sleep(250)
  await fold.click()
  await sleep(250)
  const box = page.locator('textarea:visible').first()
  for (const [index, n] of [1, 2, 1, 0].entries()) {
    const label = ['first', 'other', 'cached', 'long'][index]
    await click(page, label, row(page, n))
    await box.waitFor()
    assert.equal(await routeOf(page), '/tasks/ongoing/w0/t' + n)
    await page.waitForFunction(({ n, index }) =>
      performance.getEntriesByName('dom:task-t' + n).length === (index === 2 ? 2 : 1), { n, index })
    await sleep(250)
    if (n === 0) break
    await click(page, 'back-' + index, page.locator('[data-test=task-back]'))
    await page.waitForFunction(() => window.router.currentRoute.value.fullPath === '/tasks/ongoing')
    await row(page, n).waitFor()
    assert.equal(await routeOf(page), '/tasks/ongoing')
    await sleep(200)
  }
  await page.locator('[data-test=message-writer]').last().waitFor()
  assert.equal(await page.locator('[data-test=message-writer]').count(), short ? 1 : 2500)
  if (capture) await shot(page, id + '-thread')
  await box.focus()
  return box
}

async function stream(page, box, duration) {
  assert.equal(server.streams.size, 1)
  const start = performance.now()
  const pending = []
  const schedule = []
  let sent = 0
  let typed = ''
  const due = async ms => sleep(Math.max(0, start + ms - performance.now()))
  // Ten frames queued during reconnect, then one second at 20 Hz every 15 s.
  for (let i = 0; i < 10; i++) server.send(++sent)
  for (let t = 0; t < duration; t += 50) {
    await due(t)
    schedule.push([t, performance.now() - start])
    if (t % 15000 < 1000) server.send(++sent)
    if (t % 15000 < 2000 && t % 250 === 0) {
      const key = 'abcdefg'[typed.length % 7]
      typed += key
      pending.push(page.keyboard.press(key))
    }
  }
  await due(duration)
  await Promise.all(pending)
  await page.waitForFunction(n => document.querySelector('[data-testid=agent-draft]')?.textContent.includes('Live update ' + n), sent)
  const actual = await box.inputValue()
  assert.equal(actual, typed)
  assert.deepEqual(await page.evaluate(() => deliveries.map(e => e.seq)), Array.from({ length: sent }, (_, i) => i + 1))
  return { schedule, sent, typed, actual, duration, elapsedWithDrain: performance.now() - start }
}

async function interaction(panel, i) {
  const sample = { panel, short, route: '/tasks/ongoing' }
  const page = await open(sample)
  const id = 'interaction-' + (panel ? 'open-' : 'closed-') + i
  await record(page, id, sample, async () => {
    const box = await navigate(page, id, !i)
    return stream(page, box, mode !== 'passes' || i < 0 ? 1500 : 60000)
  })
  await page.close()
}

try {
  if (mode === 'routes') await routes()
  else for (const panel of [false, true]) {
    if (mode !== 'passes' && !short) {
      for (let i = 0; i < (mode === 'starts' ? 20 : 1); i++) {
        for (const board of [false, true]) await startup(panel, board, i)
      }
    }
    if (mode !== 'starts') {
      for (let i = mode === 'passes' ? -1 : 0; i < (mode === 'passes' ? 5 : 1); i++) await interaction(panel, i)
    }
  }
} finally {
  await browser.close()
  server.close()
}
