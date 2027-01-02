// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

test('the compiler finds all reference templates and the expected runtime sites', () => {
  const result = execFileSync(process.execPath, ['template-index.mjs'], {
    cwd: new URL('.', import.meta.url), encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  })
  const entries = result.trimEnd().split('\n').map(line => JSON.parse(line))
  const sources = new Map()
  const locations = new Set()
  const shellParts = []
  const counts = { component: 0, slot: 0, Teleport: 0, Transition: 0, TransitionGroup: 0, 'router-view': 0, html: 0 }
  const review = readFileSync(new URL('fixtures.tsv', import.meta.url), 'utf8').split('\n')
  const sites = new Map(review.filter(row => /^(DY|SL|TP|TR|TG|RV|HT)\d/.test(row)).map(row => {
    const [id, , location, part] = row.split('\t')
    return [location, { id, part }]
  }))
  const types = { component: 'DY', ShellPart: 'DY', slot: 'SL', Teleport: 'TP', Transition: 'TR', TransitionGroup: 'TG', 'router-view': 'RV' }
  let included = 0
  let repeated = 0
  for (const { owner, source, line, column, tag, attrs, conditions } of entries) {
    if (!sources.has(source)) {
      sources.set(source, readFileSync(new URL('../' + source, import.meta.url), 'utf8').split('\n'))
    }
    const key = source + ':' + line + ':' + column
    assert.equal(locations.has(key), false, key)
    locations.add(key)
    assert.ok(sources.get(source)[line - 1].slice(column - 1).startsWith('<' + tag), key)
    if (owner === 'web-admin' || owner === 'web-only' || owner === 'unreferenced' || owner === 'extensions') continue
    included++
    if (conditions.some(c => c.startsWith('v-for='))) repeated++
    const type = attrs.some(attr => attr.startsWith('v-html=')) ? 'HT' : types[tag]
    if (type && sites.has(key)) {
      const site = sites.get(key)
      assert.equal(site?.id.slice(0, 2), type, key)
      if (type === 'DY') assert.ok(attrs.includes(':is="' + site.part + '"'), key)
      sites.delete(key)
    }
    if (tag === 'ShellPart') shellParts.push(attrs.find(attr => attr.startsWith(':is=')))
    if (Object.hasOwn(counts, tag)) counts[tag]++
    if (attrs.some(attr => attr.startsWith('v-html='))) counts.html++
  }
  // Step 01 offsets are historical. Check how many have shifted.
  assert.equal(sites.size, 32)
  assert.equal(repeated, 1877)
  assert.equal(sources.size, 350)
  assert.equal(locations.size, 8771)
  assert.equal(included, 7786)
  assert.deepEqual(shellParts, [':is="part.switcher"', ':is="modeParts.sidebar"', ':is="modeParts.bar"'])
  assert.deepEqual(counts, { component: 35, slot: 59, Teleport: 12, Transition: 5, TransitionGroup: 1, 'router-view': 5, html: 18 })
})

test('the boolean matrix covers each pinned desktop component and excludes web admin', () => {
  const output = execFileSync(process.execPath, ['template-index.mjs', '--variants'], {
    cwd: new URL('.', import.meta.url), encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  })
  const variants = output.trimEnd().split('\n').map(JSON.parse)
  const owners = new Set()
  const inputs = new Set()
  for (const variant of variants) {
    assert.match(variant.owner, /^[A-Z]+\d{3}$/)
    owners.add(variant.owner)
    inputs.add(JSON.stringify([variant.owner, variant.inputs]))
  }
  assert.equal(owners.size, 311)
  assert.equal(inputs.size, 884)
  assert.equal(variants.length, inputs.size)
  const evidence = readFileSync(new URL('boolean.tsv', import.meta.url), 'utf8')
    .trimEnd().split(/\r?\n/).slice(1).map(line => line.split('\t'))
  // Compare by assignment, since the old capture order and props changed.
  const current = new Set(variants.map(({ owner, inputs }) => owner + ':' +
    (Object.keys(inputs).sort().map(k => k + '=' + Number(inputs[k])).join(',') || '-')))
  assert.equal(evidence.length, 790)
  assert.equal(evidence.filter(([id, flags]) => current.has(id + ':' + flags)).length, 758)
  const replays = new Set()
  for (const [id, , source, observation] of evidence) {
    if (source === 'flags.json') {
      assert.match(observation, new RegExp('^' + id + '-[0-9]+$'))
      assert.ok(!replays.has(observation))
      replays.add(observation)
    } else {
      if (source !== 'agentrq/frontend/test/accountStatsForks.test.js') assert.ok(existsSync(new URL('../' + source, import.meta.url)), source)
      assert.ok(observation, id)
    }
  }
  assert.equal(replays.size, 322)
  const modal = variants.filter(row => row.owner === 'C069')
  assert.equal(modal.length, 256)
  assert.ok(modal.some(({ inputs }) => inputs.teleport && inputs.show && !inputs.panel))
})
