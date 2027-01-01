// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'

export function distribution(values) {
  const sorted = values.filter(Number.isFinite).sort((a, b) => a - b)
  const p = q => sorted[Math.ceil(sorted.length * q) - 1] ?? null
  return { n: sorted.length, p50: p(.5), p95: p(.95), p99: p(.99), max: p(1) }
}

// Paint has nested entries for the document and its individual layers. Count
// the union of those intervals, never the sum of their inclusive durations.
export function occupied(spans, start, end) {
  let edge = start
  let total = 0
  for (const [a, b] of spans) {
    const stop = Math.min(end, b)
    total += Math.max(0, stop - Math.max(edge, a))
    edge = Math.max(edge, stop)
  }
  return total
}

// Match the main thread's animation frame by trace ID. An earlier frame can
// still be in flight when the DOM changes. Its presentation cannot qualify.
export function frameIndex(events, pid) {
  const frames = []
  const shown = new Map()
  const spans = { Layout: [], Paint: [], UpdateLayoutTree: [] }
  for (const e of events) {
    if (e.pid !== pid) continue
    if (e.name === 'AnimationFrame::Presentation') shown.set(e.args.id, e.ts)
    if (e.name === 'AnimationFrame' && e.ph === 'b') {
      frames.push({ id: e.args.id, start: e.ts })
    }
    if (e.name === 'AnimationFrame' && e.ph === 'e' && frames.length) frames.at(-1).end = e.ts
    if (Object.hasOwn(spans, e.name) && e.dur) spans[e.name].push([e.ts, e.ts + e.dur])
  }
  const painted = frames.flatMap(({ id, start, end }, i) => {
    const until = Math.min(frames[i + 1]?.start ?? Infinity, shown.get(id) ?? Infinity)
    if (!end || !shown.has(id) || !occupied(spans.Paint, start, until)) return []
    return [{ id, end, until, presented: shown.get(id) }]
  })
  return (start, dom) => {
    const frame = painted.find(f => f.end >= dom)
    if (!frame) return {}
    const cost = name => occupied(spans[name], start, frame.until) / 1000
    return { frame: frame.id, presentation: frame.presented, layout: cost('Layout'),
      style: cost('UpdateLayoutTree'), paint: cost('Paint') }
  }
}

export function samples(run) {
  const { marks, events, deliveries } = run
  const anchor = events?.find(e => e.name === marks[0].name)
  const zero = anchor && anchor.ts - marks[0].startTime * 1000
  const findFrame = anchor && frameIndex(events, anchor.pid)
  const rows = []
  function measure(name, receive, phase, queue = 0, last = false) {
    const after = m => m.startTime >= receive
    const when = prefix => marks.filter(m => m.name === prefix + phase && after(m)).at(last ? -1 : 0)?.startTime
    const state = when('state:')
    const dom = when('dom:')
    assert.ok(state >= receive && dom >= state, 'Missing or reversed marks for ' + phase)
    const { frame, presentation, ...costs } = findFrame?.(zero + receive * 1000, zero + dom * 1000) ?? {}
    const end = presentation ? (presentation - zero) / 1000 : dom
    const api = run.resources.filter(r => r.path.startsWith('/api/') && r.end >= receive && r.start <= end)
    rows.push({ name, queue, receive, state, dom, dispatch: state - receive, update: dom - state,
      toDOM: queue + dom - receive, frame, ...costs,
      toFrame: presentation ? queue + end - receive : null,
      api: occupied(api.map(r => [r.start, r.end]).sort((a, b) => a[0] - b[0]), receive, end) })
  }
  if (run.cache) measure(run.cache + (run.board ? ' board' : ' list'), 0, run.board ? 'board' : 'list', 0, true)
  const tasks = { first: 't1', other: 't2', cached: 't1', long: 't0' }
  for (const { name, startTime } of marks) {
    if (!name.startsWith('receive:')) continue
    const action = name.slice(8)
    if (action.startsWith('event-')) {
      const sent = deliveries[Number(action.slice(6)) - 1].sent
      measure('live', startTime, action, Math.max(0, run.origin + startTime - sent))
    } else if (action.startsWith('key-')) {
      const key = marks.find(m => m.name === 'key-start-' + action.slice(4))
      measure('key', startTime, action, startTime - key.startTime)
    } else if (action.startsWith('back-')) {
      measure('filtered return', startTime, 'route-/tasks/ongoing')
    } else if (tasks[action]) {
      measure(run.short && action === 'long' ? 'short' : action, startTime, 'task-' + tasks[action])
    } else {
      measure(action, startTime, action)
    }
  }
  return rows
}

export function resources(run) {
  const byId = new Map()
  let peak = 0
  let cpu = 0
  let gpuProcess = 0
  for (const sample of run.processes ?? []) {
    let rss = 0
    for (const p of sample.processes) {
      const delta = p.cpuTime - (byId.get(p.id) ?? p.cpuTime)
      cpu += delta
      if (p.type === 'GPU') gpuProcess += delta
      byId.set(p.id, p.cpuTime)
      rss += p.rssKiB
    }
    peak = Math.max(peak, rss)
  }
  const dropped = run.events?.filter(e => e.name === 'DroppedFrame')
  return { peakMiB: peak ? peak / 1024 : null, cpuSeconds: run.processes ? cpu : null,
    gpuProcessCpuSeconds: run.processes ? gpuProcess : null, dropped: dropped?.length ?? null,
    partial: dropped?.filter(e => e.args.hasPartialUpdate).length ?? null }
}

export function validate(records, mode) {
  assert.ok(['starts', 'smoke', 'passes', 'control'].includes(mode))
  const expected = mode === 'starts' ? 20 : mode === 'passes' ? 5 : 1
  for (const panel of [false, true]) {
    const runs = records.filter(run => run.panel === panel)
    if (mode !== 'passes' && mode !== 'control') {
      for (const board of [false, true]) {
        for (const cache of ['cold', 'warm']) {
          assert.equal(runs.filter(r => r.cache === cache && r.board === board).length, expected)
        }
      }
    }
    if (mode !== 'starts') {
      const interactions = runs.filter(run => run.sent)
      assert.equal(interactions.length, expected)
      for (const run of interactions) {
        assert.equal(run.actual, run.typed)
        assert.equal(run.duration, mode === 'passes' ? 60000 : 1500)
        assert.equal(run.sent, mode === 'passes' ? 90 : 30)
        assert.equal(run.typed.length, mode === 'passes' ? 32 : 6)
        assert.deepEqual(run.deliveries.map(d => d.seq), Array.from({ length: run.sent }, (_, i) => i + 1))
        assert.equal(run.short ?? false, mode === 'control')
        const rows = samples(run)
        for (const name of ['sidebar', 'forks', 'first', 'other', 'cached', mode === 'control' ? 'short' : 'long', 'filtered return', 'key', 'live']) {
          const count = { 'filtered return': 3, key: run.typed.length, live: run.sent }[name] ?? 1
          assert.equal(rows.filter(r => r.name === name).length, count, name)
        }
      }
    }
  }
}
