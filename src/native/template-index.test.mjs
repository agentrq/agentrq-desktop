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
  const counts = { component: 0, slot: 0, Teleport: 0, Transition: 0, TransitionGroup: 0, 'router-view': 0, html: 0 }
  const review = readFileSync(new URL('fixtures.tsv', import.meta.url), 'utf8').split('\n')
  const sites = new Map(review.filter(row => /^(DY|SL|TP|TR|TG|RV|HT)\d/.test(row)).map(row => {
    const [id, , location, part] = row.split('\t')
    return [location, { id, part }]
  }))
  const types = { component: 'DY', slot: 'SL', Teleport: 'TP', Transition: 'TR', TransitionGroup: 'TG', 'router-view': 'RV' }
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
    if (owner === 'web-admin' || owner === 'unreferenced') continue
    included++
    if (conditions.some(c => c.startsWith('v-for='))) repeated++
    if (owner === 'C040' && line === 74) {
      assert.deepEqual(conditions.slice(-2), ["node.type === 'field'", "!(node.input === 'multiline')"])
    }
    const type = attrs.some(attr => attr.startsWith('v-html=')) ? 'HT' : types[tag]
    if (type) {
      const site = sites.get(key)
      assert.equal(site?.id.slice(0, 2), type, key)
      if (type === 'DY') assert.ok(attrs.includes(':is="' + site.part + '"'), key)
      sites.delete(key)
    }
    if (Object.hasOwn(counts, tag)) counts[tag]++
    if (attrs.some(attr => attr.startsWith('v-html='))) counts.html++
  }
  assert.deepEqual([...sites.keys()], [])
  assert.equal(repeated, 1986)
  assert.equal(sources.size, 333)
  assert.equal(locations.size, 8681)
  assert.equal(included, 7849)
  assert.deepEqual(counts, { component: 34, slot: 47, Teleport: 12, Transition: 5, TransitionGroup: 1, 'router-view': 5, html: 19 })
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
  assert.equal(owners.size, 298)
  assert.equal(inputs.size, 796)
  assert.equal(variants.length, inputs.size)
  const evidence = readFileSync(new URL('boolean.tsv', import.meta.url), 'utf8')
    .trimEnd().split(/\r?\n/).slice(1).map(line => line.split('\t'))
  assert.equal(evidence.length, variants.length)
  const replays = new Set()
  for (const [index, { owner, inputs }] of variants.entries()) {
    const [id, flags, source, observation] = evidence[index]
    assert.equal(id, owner)
    const expected = Object.keys(inputs).sort().map(k => k + '=' + Number(inputs[k])).join(',')
    assert.equal(flags, expected || '-', id)
    if (source === 'flags.json') {
      assert.match(observation, new RegExp('^' + id + '-[0-9]+$'))
      assert.ok(!replays.has(observation))
      replays.add(observation)
    } else {
      assert.ok(existsSync(new URL('../' + source, import.meta.url)), source)
      assert.ok(observation, id)
    }
  }
  assert.equal(replays.size, 324)
  const modal = variants.filter(row => row.owner === 'C069')
  assert.equal(modal.length, 256)
  assert.ok(modal.some(({ inputs }) => inputs.teleport && inputs.show && !inputs.panel))
})
