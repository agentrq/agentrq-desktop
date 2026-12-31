// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { compare } from './compare.mjs'

const base = resolve(process.argv[2])
const root = join(base, 'evidence')
const browser = await createRequire(join(base, 'package.json'))('playwright').chromium.launch()
try {
  const page = await browser.newPage({ viewport: { width: 1160, height: 760 } })
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.coverage.startJSCoverage()
  await page.goto(pathToFileURL(join(root, 'index.html')).href)
  const capture = async name => {
    await page.evaluate(() => Promise.all([...document.images].map(img => img.decode())))
    await page.screenshot({ path: join(root, name + '.png') })
  }
  assert.equal(await page.locator('nav a').count(), 662)
  await page.selectOption('#controls select', 'dark-on-2')
  await capture('side')
  await page.getByText('Overlay', { exact: true }).click()
  await page.locator('[type=range]').press('ArrowLeft')
  assert.equal(await page.locator('img').last().evaluate(e => e.style.opacity), '0.49')
  await capture('overlay')
  await page.getByText('Pixel diff').click()
  await capture('diff')
  assert.match(await page.getByRole('status').innerText(), /pixels differ/)
  for (const id of ['C004', 'TP001', 'V035']) {
    await page.fill('#query', id)
    assert.equal(await page.locator('nav a').count(), 0)
  }
  for (const id of ['C125', 'SL019', 'DY018', 'SL010', 'DY030', 'DY036']) {
    await page.fill('#query', id)
    await page.locator('nav a').first().click()
    await page.waitForFunction(id => document.querySelector('h1').innerText.startsWith(id), id)
    const expected = { C125: 12, DY018: 12, SL010: 24 }[id]
    assert.equal(await page.locator('#controls option').count(), expected ?? 0)
    if (!expected) assert.match(await page.getByRole('status').innerText(), /Missing/)
    if (id === 'SL010' || id === 'DY018') {
      await page.getByText('Side by side', { exact: true }).click()
      await page.selectOption('#controls select', id === 'SL010' ? 'light-form-2' : 'dark-horizontal-2')
      await capture(id)
    }
  }
  await page.fill('#query', 'DY019')
  await page.locator('nav a').first().click()
  await page.getByText('Pinned provider selection').waitFor()
  const admin = page.locator('article').filter({ hasText: /^admin / })
  const member = page.locator('article').filter({ hasText: /^member / })
  assert.equal(await admin.locator('a[href="#B002"]').count(), 1)
  assert.equal(await member.locator('a[href="#B002"]').count(), 0)
  assert.equal(await member.locator('a[href="#ORG002"]').count(), 1)
  await capture('registry')
  await page.fill('#query', 'DY036')
  await page.locator('nav a').first().click()
  await page.getByRole('heading', { name: /^DY036/ }).waitFor()
  const picker = page.getByLabel('Provider source')
  await picker.selectOption('B005')
  await capture('providers')
  await page.locator('article a[href="#B005"]').click()
  await page.getByText(/No pinned fixture/).waitFor()
  await page.fill('#query', 'V005')
  await page.locator('nav a').first().click()
  await page.locator('h1').filter({ hasText: 'V005' }).waitFor()
  assert.ok(await page.locator('details a[href="#C125"]').count())
  await page.fill('#query', '')
  await page.evaluate(() => {
    for (const row of entries) {
      history.replaceState(null, '', '#' + row.id)
      render()
      if (!document.querySelector('h1').textContent.startsWith(row.id)) throw Error(row.id)
    }
  })
  const png = await page.evaluate(() => document.createElement('canvas').toDataURL())
  const pair = [png, png]
  assert.equal((await page.evaluate(compare, { pair, width: 300, height: 150 })).changed, 0)
  await assert.rejects(page.evaluate(compare, { pair, width: 299, height: 150 }), /Size mismatch/)
  assert.deepEqual(errors, [])
  const script = (await page.coverage.stopJSCoverage()).find(s => s.url.endsWith('/viewer.js'))
  console.log('viewer.js functions called', script.functions.filter(fn => fn.ranges[0].count).length, '/', script.functions.length)
} finally {
  await browser.close()
}
