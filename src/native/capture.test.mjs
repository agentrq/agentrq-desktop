// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { cases, widths, scales, themes } from './capture/cases.mjs'
import { fixture, files, attachments, tasks, spaces } from './capture/data.mjs'

const builds = JSON.parse(readFileSync(new URL('./capture/sources.json', import.meta.url)))

test('one fixture per context and name, upstream additions stay separate', () => {
  assert.deepEqual(widths, [800, 1023, 1024, 1440])
  assert.deepEqual(scales, [1, 1.5, 2])
  assert.deepEqual(themes, ['light', 'dark'])
  for (const track of Object.keys(builds)) {
    const rows = cases(track)
    const paths = rows.map(row => [!!row.isolated, row.name].join('/'))
    assert.equal(new Set(paths).size, rows.length)
    assert.equal(rows.length, track === 'pins' ? 24 : 56)
    for (const name of ['billing', 'organization', 'loading', 'failure', 'retry', 'member', 'team', 'workspace']) {
      assert.ok(paths.includes('true/' + name) && paths.includes('false/' + name))
    }
    for (const name of ['markdown', 'markdown-source', 'csv', 'csv-source', 'text', 'stripe-account', 'maintenance']) {
      for (const context of ['true/', 'false/']) assert.equal(paths.includes(context + name), track === 'preview')
    }
  }
})

test('disposable API responses distinguish owner, member, providers and empty lists', () => {
  const read = fixture
  assert.deepEqual(attachments.map(a => a.id), Object.keys(files))
  assert.equal(read('/auth/user', 'member').closed.pages[0], '/no-plan')
  assert.ok(!read('/auth/user', 'core').addons.includes('stripe'))
  assert.ok(read('/auth/user', 'stripe').addons.includes('stripe'))
  assert.equal(read('/organizations', 'member').accounts[0].role, 'member')
  assert.equal(read('/organizations').accounts[0].role, 'admin')
  assert.equal(read('/organization').organization.id, read('/billing/founded').subscriptions[0].organizationId)
  assert.deepEqual(read('/billing/refresh'), read('/billing'))
  assert.equal(read('/billing').seats, 2)
  assert.equal(read('/machines').machines.length, 1)
  assert.equal(read('/workspaces').workspaces.length, spaces.length + 1)
  assert.equal(read('/workspaces', 'no-archive').hasArchived, false)
  assert.equal(read('/workspaces/w0').workspace.id, spaces[1].forkOfId)
  assert.equal(read('/workspaces/w0/tasks/t0').task.attachments, attachments)
  assert.equal(read('/tasks').tasks, tasks)
  assert.equal(read('/tasks/overview').workspaces.length, tasks.length)
  assert.equal(read('/teams/red').id, read('/teams').teams[0].id)
  assert.equal(read('/teams/red/tasks').tasks.length, read('/teams/red/workspaces').workspaces.length)
  assert.equal(read('/stats').workspaces.length, 1)
  assert.deepEqual(read('/organization-invitations').invitations, [])
  for (const path of ['/workspaces', '/tasks/overview', '/teams/red/workspaces', '/stats']) {
    assert.deepEqual(read(path, 'empty').workspaces, [])
  }
  assert.deepEqual(read('/tasks', 'empty').tasks, [])
})

const evidence = process.env.VISUAL_EVIDENCE
if (evidence) {
  for (const [track, revisions] of Object.entries(builds)) {
    test(track + ' image matrix, metadata and interaction recordings', () => {
      function verify(path, extension) {
        const meta = JSON.parse(readFileSync(path + '.json'))
        const bytes = readFileSync(path + extension)
        assert.deepEqual(meta.revisions, revisions)
        assert.deepEqual(meta.errors, [])
        assert.equal(createHash('sha256').update(bytes).digest('hex'), meta.sha256, path)
        return { bytes, meta }
      }
      for (const theme of themes) {
        const root = join(evidence, track)
        for (const action of track === 'pins' ? ['drag'] : ['drag', 'scroll']) {
          const { meta } = verify(join(root, 'motion', action + '-' + theme), '.webm')
          assert.ok(action === 'drag' ? meta.middle > meta.start && meta.end < meta.start : meta.scroll > 0)
        }
        for (const row of cases(track)) for (const width of widths) for (const scale of scales) {
          const file = join(root, row.isolated ? 'isolated' : 'screen', [width, theme, scale].join('-'), row.name)
          const { bytes, meta } = verify(file, '.png')
          assert.deepEqual(meta.sample, { ...row, track, width, theme, scale })
          assert.equal(meta.dark, theme === 'dark')
          assert.equal(meta.dpr, scale)
          if (!row.isolated && row.name === 'workspace') {
            assert.ok([0, 6].includes(meta.gutter), file)
            assert.equal(meta.bounds.width + meta.gutter, 224, file)
          }
          if (row.name.endsWith('-account')) assert.match(meta.accessibility, /Type DELETE ALL MY DATA to confirm/)
          assert.equal(bytes.readUInt32BE(16), Math.round(width * scale))
          assert.equal(bytes.readUInt32BE(20), 800 * scale)
          assert.ok(meta.bounds.width > 0 && meta.bounds.height > 0, file)
        }
      }
    })
  }
}
