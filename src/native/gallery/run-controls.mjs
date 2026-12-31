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
import { now } from '../capture/data.mjs'

const base = resolve(process.argv[2])
const binary = resolve(process.argv[3])
const output = join(base, process.argv.includes('--interactions') ? 'input-evidence' : 'controls-evidence')
mkdirSync(output, { recursive: true })
const engine = process.platform === 'win32' || process.argv.includes('--chromium') ? 'chromium' : 'webkit'
// Hosted macOS WebKit defaults to text fields only. Record the unmodified
// keyboard route separately from Option+Tab and explicit activation below.
const macWebKit = process.platform === 'darwin' && engine === 'webkit'
const browser = await createRequire(join(base, 'package.json'))('playwright')[engine].launch()
const tracks = JSON.parse(readFileSync(join(base, 'tracks.json')))
const results = [], interactions = [], states = []
const hash = bytes => createHash('sha256').update(bytes).digest('hex')
const test = (page, name) => page.locator('[data-test="' + name + '"]')
const press = (page, key) => page.keyboard.press(key)

async function mount(track, panel, state, width, theme = 'light', scale = 1, count = 12) {
  const viewport = { width, height: 648 }
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale, hasTouch: state === 'touch',
    reducedMotion: state === 'reduce' ? 'reduce' : 'no-preference' })
  page.on('pageerror', e => console.error(track, panel, e.message))
  const log = await open(page, join(base, track, 'src/agentrq/frontend/dist'), { track, panel, state, theme, count })
  await page.mouse.move(1, 1)
  return { page, log, viewport }
}

// Record actual layout and accessible names, including any omissions in the reference.
function metrics() {
  return [...document.querySelectorAll('button, input, a, label, [role], [data-test]')].map(el => {
    const { x, y, width, height } = el.getBoundingClientRect()
    const style = getComputedStyle(el)
    return { id: el.id || el.dataset.test, role: el.role || el.tagName, name: el.ariaLabel,
      disabled: el.disabled, focus: el === document.activeElement, selected: el.ariaSelected,
      x, y, width, height, clipped: el.scrollWidth > el.clientWidth, scroll: el.scrollTop,
      ink: style.color, fill: style.backgroundColor, opacity: style.opacity }
  })
}

async function capture(track, theme, width, scale, panel, state) {
  const key = [track, theme, width, scale, panel, state].join('-')
  const { page, log, viewport } = await mount(track, panel, state, width, theme, scale)
  const save = page.locator('#b0')
  if (state === 'focus') {
    await press(page, 'Tab')
    await save.focus()
  }
  if (state === 'hover' || state === 'pressed') await save.hover()
  if (state === 'pressed') await page.mouse.down()
  if (panel === 'picker' || panel === 'tool') {
    const trigger = test(page, 'picker')
    if (state === 'default') await trigger.click()
    if (panel === 'tool') {
      const box = await trigger.boundingBox()
      assert.equal(box.width, 28)
      assert.equal(box.height, 28)
      assert.equal(await trigger.isDisabled(), state === 'disabled')
      if (state === 'disabled') {
        await page.mouse.click(box.x + 14, box.y + 14)
        await page.mouse.move(1, 1)
      }
      assert.equal(await trigger.getAttribute('aria-expanded'), String(state === 'default'))
    }
  }
  if (panel === 'wait') {
    // Isolate the wait control without altering its popup or its composer.
    await page.addStyleTag({ content: '[data-input-box] > :not(:has(> [data-test=task-wait-for])) { display:none!important }' })
    await page.evaluate(() => window.setBlockers(20))
    await test(page, 'task-wait-for').click()
    await test(page, 'task-wait-chosen').first().waitFor()
  }
  await page.evaluate(async () => {
    await document.fonts.ready
    for (const effect of document.getAnimations()) {
      if (effect instanceof CSSAnimation) { effect.pause(); effect.currentTime = 0 }
      else effect.finish()
    }
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  })
  const controls = await page.evaluate(metrics)
  if (panel === 'form') {
    for (const [i, height] of [38, 38, 38, 38, 38, 38, 25, 25, 25, 36, 36].entries()) {
      const button = controls.find(m => m.id === 'b' + i)
      const expected = state === 'touch' && i < 6 ? 44 : height
      assert.ok(Math.abs(button.height - expected) < 1, key + ' ' + JSON.stringify(button))
      assert.ok(button.name)
      assert.equal(button.disabled, state === 'disabled' || state === 'loading')
    }
    assert.equal(controls.filter(m => m.id === 'sidebar-mark').length, track === 'preview' ? 7 : 0)
    for (const [id, height] of Object.entries({ form: state === 'touch' ? 44 : 42, compact: 36, chat: 32 })) {
      assert.ok(Math.abs(controls.find(m => m.id === id).height - height) < 1)
    }
  }
  assert.deepEqual(log.errors, [])
  const ref = await page.screenshot({ path: join(output, key + '-web.png') })
  const file = join(output, key + '-rust.png')
  execFileSync(binary, [file, theme, 'controls', scale, track, width, state, panel, join(base, 'faces')].map(String))
  const native = readFileSync(file)
  const { image, changed, max, regions } = await page.evaluate(compare, {
    pair: [ref, native].map(buf => 'data:image/png;base64,' + buf.toString('base64')),
    width: width * scale, height: viewport.height * scale,
    bands: panel === 'form' ? [['buttons', 294 * scale], ['fields', 444 * scale],
      ['selection', 570 * scale], ['sidebar', 648 * scale]] : undefined,
  })
  writeFileSync(join(output, key + '-diff.png'), Buffer.from(image, 'base64'))
  writeFileSync(join(output, key + '.json'), JSON.stringify({ controls, tree: await page.locator('#app').ariaSnapshot() }))
  results.push({ key, track, theme, viewport, scale, panel, state, changed, max, regions,
    reference: hash(ref), native: hash(native) })
  console.log(key, changed)
  await page.close()
}

// Exercise each individual hit area separately. Hover and pressed captures
// on the main sheet show one button, because the page has only one pointer.
async function inspectStates(track, theme, width) {
  const { page, log } = await mount(track, 'form', 'default', width, theme)
  await page.addStyleTag({ content: '*{transition:none!important;animation:none!important}' })
  const ids = [...Array.from({ length: 11 }, (_, i) => '#b' + i),
    '#form', '#chat', '#compact', '#readonly', '#check', '[role=switch]', 'a',
    '[role=radiogroup] label:first-child', '[role=radiogroup] label:last-child', '[data-test=picker]']
  if (track === 'preview') ids.push('#actions')
  for (const id of ids) {
    const el = page.locator(id)
    const measure = () => el.evaluate(e => {
      const s = getComputedStyle(e)
      const { x, y, width, height } = e.getBoundingClientRect()
      return { x, y, width, height, opacity: s.opacity, fill: s.backgroundColor,
        color: s.color, border: s.borderColor, shadow: s.boxShadow, active: e.matches(':active'),
        hover: e.matches(':hover'), focused: e.matches(':focus-within'),
        checked: e.checked ?? e.querySelector('input')?.checked }
    })
    const item = { track, theme, width, id, initial: await measure() }
    await el.hover()
    item.hover = await measure()
    assert(item.hover.hover, id)
    await page.mouse.down()
    item.pressed = await measure()
    assert(item.pressed.active, id)
    await page.mouse.up()
    if (id === '[data-test=picker]') await press(page, 'Escape')
    await page.mouse.move(2, 2)
    await press(page, 'Tab')
    await (id.includes('radiogroup') ? el.locator('input') : el).focus()
    item.focus = await measure()
    assert(item.focus.focused, id)
    if (id === '#actions') assert.equal(item.focus.opacity, '1')
    states.push(item)
  }
  await page.locator(macWebKit ? '#compact' : '#form').focus()
  await press(page, 'Shift+Tab')
  assert(await page.locator(macWebKit ? '#form' : '#b10').evaluate(e => e.matches(':focus')))
  assert.deepEqual(log.errors, [])
  await page.close()
}

async function exercise(track, touch) {
  const { page, log } = await mount(track, 'form', touch ? 'touch' : 'default', touch ? 320 : 800)
  const record = { track, touch, tab: [], buttons: [], states: [] }
  const picker = test(page, 'picker')
  const search = test(page, 'picker-search')
  const list = page.getByRole('listbox')
  const key = k => press(page, k)
  const focused = el => el.evaluate(el => el === document.activeElement)
  const focusName = () => page.evaluate(() => {
    const el = document.activeElement
    return el.id || el.dataset.test || el.ariaLabel || el.tagName
  })
  const fields = ['form', 'compact', 'chat', 'readonly']
  const all = [...Array.from({ length: 11 }, (_, i) => 'b' + i), ...fields,
    'check', 'Notifications', 'A', 'INPUT', 'picker']
  for (let i = 0; i < 24; i++) {
    await key('Tab')
    record.tab.push(await focusName())
  }
  if (macWebKit && record.tab[0] === 'form') {
    const cycle = [...fields, 'BODY']
    assert.deepEqual(record.tab, record.tab.map((_, i) => cycle[i % cycle.length]))
    await key('Tab')
    assert.equal(await focusName(), 'BODY')
    record.optionTab = []
    for (let i = 0; i < 24; i++) {
      await key('Alt+Tab')
      record.optionTab.push(await focusName())
    }
    // macOS Keyboard Navigation can exclude buttons even with Option held.
    assert.deepEqual(record.optionTab.filter(id => fields.includes(id)).slice(0, 4), fields)
    if (record.optionTab[0] === 'b0') assert.deepEqual(record.optionTab.slice(0, all.length), all)
  } else {
    assert.deepEqual(record.tab.slice(0, all.length), all)
  }
  for (let i = 0; i < 11; i++) {
    const button = page.locator('#b' + i)
    await button.focus()
    assert(await focused(button))
    await button.evaluate(el => { el.onclick = () => { el.dataset.hit = String(1 + Number(el.dataset.hit || 0)) } })
    await key('Space')
    await key('Enter')
    if (touch) await button.tap()
    else {
      await button.hover()
      await page.mouse.down()
      assert(await button.evaluate(el => el.matches(':active')))
      await page.mouse.up()
    }
    assert.equal(await button.getAttribute('data-hit'), '3')
    record.buttons.push(await button.boundingBox())
  }
  await page.locator('#form').fill('An edited workspace')
  await page.locator('label[for=form]').click()
  assert(await focused(page.locator('#form')))
  await page.locator('#check').focus()
  await key('Space')
  assert(await page.locator('#check').isChecked())
  const toggle = page.getByRole('switch', { name: 'Notifications' })
  await toggle.focus()
  await key('Space')
  assert.equal(await toggle.getAttribute('aria-checked'), 'true')
  await key('Enter')
  assert.equal(await toggle.getAttribute('aria-checked'), 'false')
  await page.getByRole('radio').first().focus()
  await key('ArrowRight')
  assert(await page.getByRole('radio').last().isChecked())
  assert.equal(await page.locator('#form').inputValue(), 'An edited workspace')
  assert.equal(await toggle.getAttribute('aria-checked'), 'false')
  assert(await page.locator('#check').isChecked())
  await picker.focus()
  await key('ArrowDown')
  await search.waitFor()
  assert(await focused(search))
  const long = test(page, 'picker-option-label').nth(1)
  await long.hover()
  assert.equal(await long.getAttribute('title'), await long.textContent())
  assert.equal(await test(page, 'picker-option-detail').count(), track === 'preview' ? 1 : 0)
  await page.mouse.move(1, 1)
  for (let i = 0; i < 10; i++) await key('ArrowDown')
  const offset = await list.evaluate(el => el.scrollTop)
  assert(offset > 0)
  await page.setViewportSize({ width: 320, height: 610 })
  await page.waitForFunction(y => document.querySelector('[role=listbox]').scrollTop === y, offset)
  record.states.push({ offset, menu: await test(page, 'picker-menu').boundingBox() })
  await search.fill('no-such-item')
  await key('Enter')
  assert(await test(page, 'picker-empty').isVisible())
  await search.fill('blocked')
  await key('Enter')
  assert(await focused(picker))
  assert.match(await picker.innerText(), /Blocked/)
  await key('Space')
  await search.fill('blocked')
  await key('Enter')
  assert.doesNotMatch(await picker.innerText(), /Blocked/)
  await key('ArrowUp')
  await key('Escape')
  assert(await focused(picker))
  if (track === 'preview') {
    const actions = page.locator('#actions')
    await actions.focus()
    assert.equal(await actions.evaluate(el => getComputedStyle(el).opacity), '1')
    assert.equal((await actions.boundingBox()).width, 18)
    if (touch) await actions.tap()
  }
  assert.deepEqual(log.errors, [])
  await page.close()

  const small = await mount(track, 'form', 'default', 320, 'light', 1, 8)
  // Clicking a button need not give it keyboard focus in WebKit. Capture
  // the mixed-input route before starting a separate keyboard-only walk.
  const short = test(small.page, 'picker')
  const menu = test(small.page, 'picker-menu')
  await short.click()
  await menu.waitFor()
  assert.equal(await test(small.page, 'picker-search').count(), 0)
  record.clickFocus = await small.page.evaluate(() => {
    const el = document.activeElement
    return el.dataset.test || el.tagName
  })
  await press(small.page, 'a')
  record.afterClickKey = await small.page.locator('[data-active=true]').getAttribute('data-value')
  if (record.clickFocus === 'picker') assert.equal(record.afterClickKey, '1')
  await short.click()
  await menu.waitFor({ state: 'hidden' })
  // A short menu keeps the preceding typeahead prefix for 600 ms.
  await small.page.clock.setFixedTime(new Date(Date.parse(now) + 601))
  await short.focus()
  await press(small.page, 'ArrowDown')
  await menu.waitFor()
  assert(await focused(short))
  for (const k of ['End', 'Home', 'a', 'Enter']) await press(small.page, k)
  assert.match(await short.innerText(), /very long/)
  assert(await focused(short))
  assert.deepEqual(small.log.errors, [])
  await small.page.close()
  interactions.push(record)
}

async function waitMenu(track, width) {
  const { page, log } = await mount(track, 'wait', 'slot', width)
  const trigger = test(page, 'task-wait-for')
  const attach = test(page, 'task-attach')
  const slot = await page.locator('#after').count()
  assert.equal(slot, track === 'preview' ? 1 : 0)
  const upload = page.waitForEvent('filechooser')
  await attach.click()
  await (await upload).setFiles({ name: 'sample.txt', mimeType: 'text/plain', buffer: Buffer.from('sample') })
  assert.deepEqual(await page.evaluate(() => window.files), ['sample.txt'])
  const cancel = page.waitForEvent('filechooser')
  await attach.click()
  await (await cancel).setFiles([])
  const states = []
  await trigger.click()
  await test(page, 'blocker-search').waitFor()
  for (const count of [0, 1, 6, 20, 2]) {
    await page.evaluate(n => window.setBlockers(n), count)
    await page.waitForFunction(n => document.querySelectorAll('[data-test=task-wait-chosen]').length === n, count)
    if (count === 6) await page.setViewportSize({ width: 320, height: 520 })
    // Simulate visual-only resizing with an offset, as a soft keyboard does.
    await page.evaluate(height => {
      const viewport = window.visualViewport
      Object.defineProperties(viewport, { height: { configurable: true, value: height },
        offsetTop: { configurable: true, value: 12 } })
      viewport.dispatchEvent(new Event('resize'))
    }, count >= 6 ? 340 : 456)
    const menu = trigger.locator('..').locator('div').first()
    const box = await menu.boundingBox()
    const edge = (count >= 6 ? 340 : 456) + 12
    states.push({ count, edge, box, trigger: await trigger.boundingBox(),
      aboveKeyboard: box.y + box.height <= edge - 7 })
    if (track === 'preview') assert(states.at(-1).aboveKeyboard, JSON.stringify(states.at(-1)))
    if (count === 20) {
      assert.equal(await test(page, 'blocker-search').count(), 0)
      await test(page, 'task-wait-remove').last().click()
      assert.equal(await test(page, 'task-wait-chosen').count(), 19)
    }
  }
  await test(page, 'blocker-search').focus()
  // Vue rejects bubbled events time-stamped at the ancestor listener’s attachment time.
  await page.clock.setFixedTime(new Date(Date.parse(now) + 1))
  await press(page, 'Escape')
  assert(await trigger.evaluate(el => document.activeElement === el))
  assert.deepEqual(log.errors, [])
  interactions.push({ track, width, slot, states, file: await page.evaluate(() => window.files), tree: await page.locator('#app').ariaSnapshot() })
  await page.close()
}

// Preserve screenshots and independent input traces if one keyboard route
// fails. Report all failures and still fail the job after collecting evidence.
const failures = []
async function probe(fn, ...args) {
  try {
    await fn(...args)
  } catch (error) {
    const name = [fn.name, ...args].join(' ')
    console.error(name, error)
    failures.push({ name, error: error.stack })
    for (const context of browser.contexts()) await context.close()
  }
}

try {
  for (const track of Object.keys(tracks)) {
    for (const touch of [false, true]) await probe(exercise, track, touch)
    for (const width of [320, 800]) await probe(waitMenu, track, width)
    for (const theme of ['light', 'dark']) {
      for (const width of [320, 800]) await probe(inspectStates, track, theme, width)
    }
    if (process.argv.includes('--interactions')) continue
    for (const theme of ['light', 'dark']) {
      for (const scale of [1, 1.5, 2]) {
        for (const width of [320, 800]) await capture(track, theme, width, scale, 'form', 'default')
      }
      for (const state of ['disabled', 'answered', 'selected', 'loading', 'error', 'touch', 'hover', 'pressed', 'focus']) {
        await capture(track, theme, 320, 1, 'form', state)
      }
      for (const panel of track === 'preview' ? ['picker', 'wait', 'tool'] : ['picker', 'wait']) {
        for (const width of [320, 800]) {
          await capture(track, theme, width, 1, panel, 'default')
          if (panel === 'tool') {
            for (const state of ['selected', 'disabled']) await capture(track, theme, width, 1, panel, state)
          }
        }
      }
    }
  }
  assert.deepEqual(failures, [])
} finally {
  writeFileSync(join(output, 'report.json'), JSON.stringify({
    engine, browser: browser.version(), os: process.platform, arch: process.arch, tracks, results, interactions, states, failures,
  }, null, 2))
  await browser.close()
}
