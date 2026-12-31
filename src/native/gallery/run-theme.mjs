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
import { compare } from './compare.mjs'

const base = resolve(process.argv[2])
const binary = resolve(process.argv[3])
const output = join(base, 'theme-evidence')
mkdirSync(output, { recursive: true })
const engine = process.platform === 'win32' ? 'chromium' : 'webkit'
const browser = await createRequire(join(base, 'package.json'))('playwright')[engine].launch()
const tracks = JSON.parse(readFileSync(join(base, 'tracks.json')))
const results = []
const monospace = process.platform === 'linux'
  ? execFileSync('fc-match', ['-f', '%{family[0]}', 'monospace'], { encoding: 'utf8' })
  : process.platform === 'win32' ? 'Consolas' : 'Menlo'
const hash = bytes => createHash('sha256').update(bytes).digest('hex')

function measure() {
  const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
  function rgba(color) {
    ctx.clearRect(0, 0, 1, 1)
    ctx.fillStyle = color
    ctx.fillRect(0, 0, 1, 1)
    return Array.from(ctx.getImageData(0, 0, 1, 1).data)
  }
  return [...document.querySelectorAll('#app *')].map(el => {
    const style = getComputedStyle(el)
    const properties = [
      'opacity', 'borderRadius', 'borderWidth', 'borderColor', 'boxShadow', 'padding', 'gap',
      'fontFamily', 'fontWeight', 'fontSize', 'fontFeatureSettings', 'lineHeight', 'letterSpacing',
      'textOverflow', 'transitionDuration', 'transitionTimingFunction', 'animationName',
      'animationDuration', 'animationTimingFunction', 'flexDirection', 'outline',
    ]
    const result = {
      tag: el.localName, id: el.dataset.test || el.dataset.token, label: el.getAttribute('aria-label'),
      rect: el.getBoundingClientRect().toJSON(), foreground: rgba(style.color), fill: rgba(style.backgroundColor),
      ...Object.fromEntries(properties.map(key => [key, style[key]])),
    }
    if (el.firstChild?.nodeType === Node.TEXT_NODE) {
      const range = document.createRange()
      range.selectNodeContents(el.firstChild)
      result.lines = [...range.getClientRects()].map(r => r.toJSON())
      if (el.childNodes.length === 1 && style.display === 'block' && el.localName !== 'svg') {
        const marker = document.createElement('i')
        marker.style.cssText = 'display:inline-block;width:0;height:0;vertical-align:baseline'
        el.append(marker)
        result.baseline = marker.getBoundingClientRect().y
        marker.remove()
      }
    }
    return result
  })
}

async function capture(track, theme, width, state, scale) {
  const key = [track, theme, width, state, scale].join('-')
  const viewport = { width, height: 580 }
  const page = await browser.newPage({
    viewport, deviceScaleFactor: scale, hasTouch: state === 'touch',
    reducedMotion: state === 'reduce' ? 'reduce' : 'no-preference',
  })
  page.on('pageerror', e => console.error(key, e.message))
  const log = await open(page, join(base, track, 'src/agentrq/frontend/dist'), { track, theme })
  const action = page.locator('[data-test=export-data]')
  const menu = page.locator('button[aria-label="ongoing actions"]')
  await page.mouse.move(1, 1)
  if (state === 'link-hover') await page.locator('a').first().hover()
  if (state === 'hover') await menu.hover()
  if (state === 'action-hover') await action.hover()
  if (state === 'focus' || state === 'menu-focus') {
    await page.keyboard.press('Tab')
    const target = state === 'focus' ? action : menu
    await target.focus()
    assert(await target.evaluate(el => el.matches(':focus-visible')))
  }
  const time = ['motion', 'reduce'].includes(state) ? 250 : 0
  await page.evaluate(async ms => {
    await document.fonts.ready
    for (const effect of document.getAnimations()) {
      if (effect instanceof CSSAnimation) {
        effect.pause()
        effect.currentTime = ms
      } else effect.finish()
    }
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  }, time)
  const measurements = await page.evaluate(measure)
  const paragraphs = measurements.filter(m => m.tag === 'p')
  assert.equal(paragraphs.length, 2)
  assert.equal(await page.locator('.md-body br').count(), track === 'pins' ? 2 : 1)
  assert.deepEqual(log.errors, [])
  const row = measurements.find(m => m.id === 'export-row')
  assert.equal(!!row, track !== 'pins')
  if (row) {
    assert.equal(row.flexDirection, width < 640 ? 'column' : 'row')
    assert.equal(row.gap, width < 640 ? '12px' : '24px')
    const button = measurements.find(m => m.id === 'export-data')
    assert.ok(Math.abs(button.rect.right - width + 16) < 0.1)
    assert.ok(Math.abs(button.rect.height - (state === 'touch' ? 44 : 38)) < 1)
    assert.equal(button.transitionDuration, '0.15s')
  }
  const marks = measurements.filter(m => m.id === 'sidebar-mark')
  assert.equal(marks.length, track === 'preview' ? 14 : 0)
  if (marks.length) {
    assert.deepEqual(marks.slice(0, 7).map(m => m.label), ['Task ongoing', 'Task ongoing, agent offline',
      'Blocked', 'Waiting on you', 'Not started', 'Completed', 'No current task'])
    assert.equal(marks[1].animationDuration, '2s')
    assert.equal(measurements.filter(m => m.animationName === 'spin').length, state === 'reduce' ? 0 : 2)
    assert.equal(marks[8].rect.y - marks[7].rect.y, 29)
    const control = measurements.find(m => m.label === 'ongoing actions')
    assert.equal(control.rect.width, 18)
    assert.equal(control.opacity, width < 768 || ['hover', 'link-hover', 'menu-focus'].includes(state) ? '1' : '0')
    assert(await page.locator('.truncate').first().evaluate(el => el.scrollWidth > el.clientWidth))
  }
  const ref = await page.screenshot({ path: join(output, key + '-web.png') })
  const file = join(output, key + '-rust.png')
  execFileSync(binary, [file, theme, 'theme', scale, track, width, state, monospace, join(base, 'faces')].map(String))
  const native = readFileSync(file)
  const { image, changed, max, regions } = await page.evaluate(compare, {
    pair: [ref, native].map(buf => 'data:image/png;base64,' + buf.toString('base64')),
    width: width * scale, height: viewport.height * scale,
    bands: Object.entries({ swatches: 44, inter: 128, mono: 164, icons: 188,
      markdown: 244, action: 352, sidebar: viewport.height }).map(([name, bottom]) => [name, bottom * scale]),
  })
  writeFileSync(join(output, key + '-diff.png'), Buffer.from(image, 'base64'))
  writeFileSync(join(output, key + '.json'), JSON.stringify(measurements))
  assert.equal(Object.values(regions).reduce((sum, count) => sum + count, 0), changed)
  results.push({ key, track, theme, viewport, state, scale, time, changed, max, regions, reference: hash(ref), native: hash(native) })
  console.log(key, changed)
  await page.close()
}

try {
  for (const track of Object.keys(tracks)) {
    for (const theme of ['light', 'dark']) {
      for (const scale of [1, 1.5, 2]) {
        for (const width of [320, 800]) await capture(track, theme, width, 'default', scale)
      }
      if (track === 'pins') continue
      for (const width of [639, 640]) await capture(track, theme, width, 'default', 1)
      for (const state of ['touch', 'action-hover', 'focus']) await capture(track, theme, state === 'touch' ? 320 : 800, state, 1)
      if (track !== 'preview') continue
      for (const width of [767, 768]) await capture(track, theme, width, 'default', 1)
      for (const state of ['hover', 'link-hover', 'menu-focus', 'motion', 'reduce']) await capture(track, theme, 800, state, 1)
    }
  }
} finally {
  writeFileSync(join(output, 'report.json'), JSON.stringify({
    engine, browser: browser.version(), os: process.platform, arch: process.arch, monospace, tracks, results,
  }, null, 2))
  await browser.close()
}
