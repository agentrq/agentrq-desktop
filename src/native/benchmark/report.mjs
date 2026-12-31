// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { distribution, samples, resources, validate } from './metrics.mjs'

const dir = resolve(process.argv[2])
const mode = basename(dir).split('-').at(-1)
const files = readdirSync(dir).filter(f => f.endsWith('.json.gz') && !f.includes('--1'))
const runs = files.map(file => ({ file, ...JSON.parse(gunzipSync(readFileSync(join(dir, file)))) }))
assert.ok(runs.length, 'No benchmark recordings')
const { source, hardware } = runs[0]
for (const run of runs) {
  assert.deepEqual(run.source, source)
  if (hardware.engine === 'chromium') {
    assert.ok(run.events.some(e => e.name === 'AnimationFrame::Presentation'))
    assert.ok(run.processes.length >= 2)
  }
  assert.deepEqual(run.hardware, hardware)
}
validate(runs, mode)
const rows = []
const stats = []
for (const r of runs) {
  for (const row of samples(r)) rows.push({ file: r.file, panel: r.panel, ...row })
  const waits = r.resources.filter(item => item.path.startsWith('/api/') && item.request)
  const timing = kind => distribution(r.requests.filter(req => req.kind === kind).map(req => req.ms))
  stats.push({ file: r.file, panel: r.panel, ...resources(r), server: timing('fixture'), fileRead: timing('file'),
    apiWait: distribution(waits.map(req => req.firstByte - req.request)),
    indexedDB: distribution(r.storageSpans.map(tx => tx.end - tx.start)),
    scheduleError: distribution((r.schedule ?? []).map(([target, actual]) => Math.abs(target - actual))),
    drain: r.elapsedWithDrain - r.duration })
}
const metrics = ['toFrame', 'queue', 'dispatch', 'update', 'style', 'layout', 'paint', 'api', 'toDOM']
const summary = [false, true].flatMap(panel => {
  const part = rows.filter(row => row.panel === panel)
  return [...new Set(part.map(r => r.name))].map(name => {
    const group = part.filter(r => r.name === name)
    const frames = new Set(group.filter(r => r.frame).map(r => r.file + ':' + r.frame)).size
    return { name, panel, count: group.length, frames,
      ...Object.fromEntries(metrics.map(key => [key, distribution(group.map(r => r[key]))])) }
  }).sort((a, b) => (b.toFrame.p95 ?? b.toDOM.p95) - (a.toFrame.p95 ?? a.toDOM.p95))
})
writeFileSync(join(dir, 'report.json'), JSON.stringify({ source, hardware, summary, stats, rows }, null, 2))
const fmt = value => value === null ? '—' : value.toFixed(1)
const warnings = runs.flatMap(r => (r.warnings ?? []).map(w => r.file + ' · ' + w))
const table = ['# Renderer diagnostics · ' + basename(dir), '',
  ...warnings, 'Milliseconds, nearest-rank p95 except where indicated. Shared frames can contain many updates. The compositor timestamp is a proxy for display. Missing observations are shown as —.', '',
  '| Panel | Interaction | N | Frames | Frame p50 | Frame p95 | Frame p99 | Queue | Dispatch | Vue flush | Style | Layout | Paint | API | To DOM |',
  '|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|',
  ...summary.map(row => ['| ' + (row.panel ? 'Open' : 'Closed'), row.name, row.count, row.frames,
    ...[row.toFrame.p50, row.toFrame.p95, row.toFrame.p99, ...metrics.slice(1).map(k => row[k].p95)].map(fmt)].join(' | ') + ' |')]
writeFileSync(join(dir, 'ranking.md'), table.join('\n') + '\n')
console.log(table.join('\n'))
