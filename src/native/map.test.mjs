// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { readFileSync, existsSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join } from 'node:path'
import { test } from 'node:test'
import { members } from '../agentrq/desktop/src/contract.js'

const file = name => new URL(name, import.meta.url)
const lines = name => readFileSync(file(name), 'utf8').trimEnd().split(/\r?\n/)
const rows = name => lines(name + '.tsv').map(row => row.split('\t'))
const fixtures = rows('fixtures').slice(1)
const byId = new Map(fixtures.map(row => [row[0], row]))

// The capture tables describe Step 01. Keep retired IDs there, never
// attribute their observations to replacements introduced in v0.39.2.
const retired = new Set(['C138', 'V035'])
const added = new Set(['C154','C155','C156','C157','C158','C159','C160','C161','B005','B006','B007','V036'])

test('each checklist ID has a distinct fixture, a source, consuming screens and cases', () => {
  assert.equal(byId.size, 603)
  assert.equal(fixtures.length, byId.size)
  assert.equal(new Set(fixtures.map(row => row[1])).size, byId.size)
  for (const [id, fixture, source] of rows('components')) {
    if (added.has(id)) {
      assert.ok(existsSync(file('../' + source)), source)
      continue
    }
    assert.deepEqual(byId.get(id).slice(0, 3), [id, fixture, source])
  }
  for (const row of fixtures) {
    const [id, , source, , screens] = row
    assert.equal(row.length, 6, id)
    assert.ok(row.every(Boolean), id)
    if (!retired.has(id)) assert.ok(existsSync(file('../' + source.split(':')[0])), source)
    for (const screen of screens.split(',')) {
      assert.match(screen, /^A?V\d{3}$/, id)
      assert.ok(byId.has(screen), screen)
    }
  }
})

test('each reference feature and each qualified bridge member has an owner, test and OS status', () => {
  const parity = lines('../../docs/agents/desktop-tauri-parity.md')
  const platform = rows('platform').slice(1)
  const source = parity.flatMap((line, i) =>
    /^\| (?!Feature \||Member \||Check \|)/.test(line) ? [i + 1] : [])
  assert.equal(source.length, 114)
  assert.deepEqual(platform.map(row => Number(row[0])), source)
  const bridge = []
  for (const [line, label, owner, proof, ...status] of platform) {
    const cells = parity[line - 1].slice(1, -1).split(' | ').map(c => c.trim())
    assert.ok(owner && proof && proof !== '—', label)
    const excluded = [106, 140, 141, 142, 152, 176, 177, 178, 193].includes(Number(line))
    assert.deepEqual(status, excluded ? Array(3).fill('out-of-scope') : cells.slice(-3).map(c => c.startsWith('—') ? 'n/a' : 'open'))
    if (line >= 164 && line <= 193) {
      const names = label.split(', ')
      for (const name of names) assert.ok(cells[0].includes('`' + name.split('.').at(-1) + '`') ||
        cells[0].includes('`' + name + '`'), name)
      bridge.push(...names)
    } else assert.equal(label, cells[0])
  }
  const contract = members().map(([path]) => path)
  assert.deepEqual(bridge.sort(), [...contract, 'extensions.downloadNode', 'extensions.cancelNodeDownload',
    'extensions.onNodeProgress', 'panel.send', 'panel.onMessage'].sort())
})

test('both Linux reference runs sampled every Step 01 route, with separate connection and generated controls', () => {
  const samples = rows('linux').slice(1)
  const paths = rows('routes').slice(1).map(([path]) => path).filter(path => path !== '/analytics')
  for (const run of ['core', 'pro']) {
    assert.deepEqual(samples.filter(([id, path]) => id === run && !path.includes('?')).map(row => row[1]), paths)
  }
  const observed = new Set()
  for (const [run, , matched, mounted, controls] of samples) {
    if (run !== 'connect') for (const route of matched.split(',')) assert.ok(paths.includes(route), route)
    const ids = mounted.split(',')
    for (const id of ids) {
      assert.ok(byId.has(id), id)
      const consumers = byId.get(id)[4].split(',')
      assert.ok(consumers.some(screen => ids.includes(screen)), id + ' on ' + matched)
      observed.add(id)
    }
    assert.ok(controls)
  }
  for (const id of ['V002', 'A006', 'A018', 'C099', 'TM012', 'PR027', 'WH006']) assert.ok(observed.has(id), id)
})

// CI checks the registers without downloading the task attachments.
// A reviewer with the extracted evidence can also verify the PNG bytes.
function checkCapture(path, digest) {
  assert.match(digest, /^[a-f0-9]{64}$/)
  if (process.env.REFERENCE_CAPTURES) {
    const bytes = readFileSync(join(process.env.REFERENCE_CAPTURES, path))
    assert.equal(createHash('sha256').update(bytes).digest('hex'), digest, path)
  }
}

test('each owner missing from the original route scan has a separate Linux fixture capture', () => {
  const original = new Set(rows('linux').slice(1).flatMap(row => row[3].split(',')))
  const additional = rows('isolated').slice(1)
  const missing = rows('components').filter(([id]) => !added.has(id) && !original.has(id)).map(([id]) => id)
  assert.deepEqual(additional.map(row => row[0]), missing.sort())
  const captures = new Map()
  for (const [id, fixture, replay, image, digest, source] of additional) {
    assert.equal(fixture, byId.get(id)[1])
    assert.match(replay, /^[A-Z]+[0-9]{3}-[0-9]+$/)
    const host = replay.split('-')[0]
    // A card can render multiple controls in one capture.
    assert.ok(host === id || (host === 'A019' && id.startsWith('A')), id)
    assert.equal(image, 'gallery/' + replay + '.png')
    checkCapture(image, digest)
    if (captures.has(image)) assert.equal(captures.get(image), digest)
    captures.set(image, digest)
    if (source !== 'agentrq/frontend/test/accountStatsForks.test.js') assert.ok(existsSync(file('../' + source)), source)
  }
  assert.equal(captures.size, 134)
})

test('billing captures distinguish the server, injected responses and recovery', () => {
  const states = new Map(rows('billing').slice(1).map(([name, path, owners, controls, digest]) => {
    assert.ok(rows('routes').some(row => row[0] === path))
    for (const owner of owners.split(',')) assert.ok(byId.has(owner), owner)
    assert.ok(Number(controls) > 0)
    assert.match(name, /^[a-z-]+$/)
    checkCapture(name + '.png', digest)
    return [name, { path, owners, controls, digest }]
  }))
  assert.equal(rows('billing').length, 9)
  assert.equal(states.size, 8)
  assert.equal(states.get('billing').path, '/billing')
  assert.deepEqual(states.get('admin-redirect'), states.get('billing'))
  assert.equal(states.get('organization').path, '/settings')
  assert.equal(states.get('fixture-member-no-plan').path, '/no-plan')
  assert.equal(states.get('fixture-member-no-plan').owners, 'AV008')
  assert.ok(states.get('fixture-offer').owners.split(',').includes('B004'))
  assert.notEqual(states.get('fixture-billing-error').digest, states.get('billing-tab').digest)
  assert.deepEqual(states.get('billing-recovered'), states.get('billing-tab'))
})
