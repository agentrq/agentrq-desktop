// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { calls, nativeCalls, differences } from './drift.mjs'

test('report both sides of every rename, plus additions and removals', () => {
  for (const kind of ['route', 'API', 'bridge']) {
    assert.deepEqual(differences(kind, ['same', 'new', 'added'], ['old', 'same', 'removed']), [
      '+ ' + kind + ' new', '+ ' + kind + ' added',
      '- ' + kind + ' old', '- ' + kind + ' removed',
    ])
  }
})

test('match encoded paths to actual request constructors and diagnose stale callers', () => {
  const web = calls([
    'const url = id => `/tasks/${encodeURIComponent(id)}`',
    'export const update = id => apiCall(url(id), "failed", { method: "PATCH" })',
    'export function read(id) { const path = "/api/v1/tasks/" + id; return fetch(path) }',
    'const other = () => fetch("https://example.org/")',
  ].join('\n'), 'api.js')
  const rust = nativeCalls(`
    /// GET /api/v1/tasks/{id} — read
    pub fn read() { Request::new(Method::GET, "/api/v1/tasks/{id}", &[id]) }
    /// PATCH /api/v1/tasks/{id} — rename
    pub fn old() { Request::new(
        Method::PUT, "/api/v1/tasks/{id}", &[id]) }`.replaceAll('    ///', '///'))
  assert.deepEqual(differences('API', web, rust), [
    '+ API PATCH /api/v1/tasks/{} update', '- API PUT /api/v1/tasks/{} rename',
  ])
})

test('conditional paths and verbs stay paired, with query strings ignored', () => {
  const web = calls(`
    const upload = id => hookJSON(id ? "/" + id : "", { method: id ? "PUT" : "POST" })
    const list = () => apiFetch("/api/v1/tasks?q=1")
    const erase = id => webhookJSON("/tasks/" + id, jsonInit("DELETE"))
  `, 'api.js')
  assert.deepEqual([...web], [
    'PUT /api/v1/hooks/{} upload', 'POST /api/v1/hooks upload',
    'GET /api/v1/tasks list', 'DELETE /api/v1/tasks/{} erase',
  ])
})

test('unrecognized dynamic calls require review and relative paths are checked', () => {
  assert.deepEqual([...calls(`
    export function submit() { return apiFetch('/next', {method: 'PATCH'}) }
    export const unknown = () => apiCall(buildURL())
    export const dynamic = path => apiFetch(path)
  `, 'api.js')], [
    'PATCH /api/v1/next submit', 'unresolved URL in unknown', 'unresolved URL in dynamic',
  ])
})
