// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { readFileSync, existsSync } from 'node:fs'
import { test } from 'node:test'
import { members } from '../agentrq/desktop/src/contract.js'

const file = name => new URL(name, import.meta.url)
const lines = name => readFileSync(file(name), 'utf8').trimEnd().split(/\r?\n/)
const rows = name => lines(name + '.tsv').map(row => row.split('\t'))
const fixtures = rows('fixtures').slice(1)
const byId = new Map(fixtures.map(row => [row[0], row]))

test('each checklist ID has a distinct fixture, a source, consuming screens and cases', () => {
  assert.equal(byId.size, 603)
  assert.equal(fixtures.length, byId.size)
  assert.equal(new Set(fixtures.map(row => row[1])).size, byId.size)
  for (const [id, fixture, source] of rows('components')) {
    assert.deepEqual(byId.get(id).slice(0, 3), [id, fixture, source])
  }
  for (const row of fixtures) {
    const [id, , source, , screens] = row
    assert.equal(row.length, 6, id)
    assert.ok(row.every(Boolean), id)
    assert.ok(existsSync(file('../' + source.split(':')[0])), source)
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
    assert.deepEqual(status, cells.slice(-3).map(c => c.startsWith('—') ? 'n/a' : 'open'))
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

test('both Linux reference runs sampled every route, with separate connection and generated controls', () => {
  const samples = rows('linux').slice(1)
  const paths = rows('routes').slice(1).map(([path]) => path)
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
