// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

test('the compiler finds all reference templates and the expected runtime sites', () => {
  const result = execFileSync(process.execPath, ['template-index.mjs'], {
    cwd: new URL('.', import.meta.url), encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  })
  const entries = result.trimEnd().split('\n').map(line => JSON.parse(line))
  const sources = new Map()
  const locations = new Set()
  const counts = { component: 0, slot: 0, Teleport: 0, Transition: 0, TransitionGroup: 0, 'router-view': 0, html: 0 }
  let included = 0
  for (const { owner, source, line, column, tag, attrs } of entries) {
    if (!sources.has(source)) {
      sources.set(source, readFileSync(new URL('../' + source, import.meta.url), 'utf8').split('\n'))
    }
    const key = source + ':' + line + ':' + column
    assert.equal(locations.has(key), false, key)
    locations.add(key)
    assert.ok(sources.get(source)[line - 1].slice(column - 1).startsWith('<' + tag), key)
    if (owner === 'web-admin' || owner === 'unreferenced') continue
    included++
    if (Object.hasOwn(counts, tag)) counts[tag]++
    if (attrs.some(attr => attr.startsWith('v-html='))) counts.html++
  }
  assert.equal(sources.size, 333)
  assert.equal(locations.size, 8681)
  assert.equal(included, 7849)
  assert.deepEqual(counts, { component: 34, slot: 47, Teleport: 12, Transition: 5, TransitionGroup: 1, 'router-view': 5, html: 19 })
})
