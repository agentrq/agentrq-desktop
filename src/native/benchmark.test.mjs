// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { test } from 'node:test'
import { EventEmitter, once } from 'node:events'
import { get } from 'node:http'
import { fileURLToPath } from 'node:url'
import { distribution, frameIndex, occupied, resources, samples, validate } from './benchmark/metrics.mjs'
import { forks, response, serve } from './benchmark/replay.mjs'
import { instrument, monitor, snapshot, trace } from './benchmark/trace.mjs'

test('10k tasks use real paging, status filters, team and workspace scopes', () => {
  const read = (path, q) => response(path, new URLSearchParams(q))
  const list = read('/tasks', 'limit=10000').tasks
  assert.equal(new Set(list.map(t => t.id)).size, 10000)
  assert.deepEqual(read('/tasks', 'offset=9998&limit=10').tasks, list.slice(-2))
  assert.deepEqual(read('/workspaces/w0/tasks').tasks, list.slice(0, 3))
  assert.equal(read('/workspaces/w0').workspace.name, 'Observatory')
  assert.equal(read('/teams/red/tasks').tasks.length, 2)
  assert.equal(read('/auth/user').role, 'admin')
  assert.ok(read('/tasks', 'status=completed').tasks.every(t => t.status === 'completed'))
  assert.equal(read('/tasks/overview').workspaces.length, read('/workspaces').workspaces.length)
  assert.equal(read('/workspaces').workspaces.filter(w => w.forkOfId === 'w0').length, forks)
  const thread = read('/workspaces/w0/tasks/t0').task.messages
  assert.equal(thread.length, 5000)
  assert.ok(thread.some(m => m.text.includes('```js')))
  assert.equal(thread.filter(m => m.attachments && m.text.includes('![Sky]')).length, 50)
  assert.equal(read('/workspaces/w0/tasks/t1').task.messages.length, 2)
})

test('loopback stream delivers ordered snapshots and reports file and API timing', async t => {
  const s = await serve(fileURLToPath(new URL('../agentrq/desktop/src/renderer/', import.meta.url)))
  t.after(() => s.close())
  const resource = path => fetch(s.url + path)
  const html = await resource('/')
  assert.match(html.headers.get('Server-Timing'), /^file;dur=/)
  assert.match(await html.text(), /main.js/)
  assert.match(await (await resource('/site')).text(), /Observation station/)
  assert.equal((await resource('/attachments/sky')).headers.get('Content-Type'), 'image/png')
  assert.deepEqual((await (await resource('/api/v1/tasks?limit=1')).json()).tasks.map(t => t.id), ['t0'])
  assert.equal(s.requests.at(-1).kind, 'fixture')
  const request = get(s.url + '/api/v1/workspaces/w0/events')
  const [stream] = await once(request, 'response')
  const iterator = stream[Symbol.asyncIterator]()
  assert.match(String((await iterator.next()).value), /ready/)
  assert.equal(s.streams.size, 1)
  s.send(7)
  const { type, payload, sent } = JSON.parse(String((await iterator.next()).value).slice(6))
  assert.ok(sent > 0)
  assert.equal(type, 'agent.draft')
  assert.equal(payload.seq, 7)
  assert.equal(payload.taskId, 't0')
  request.destroy()
})

test('nearest rank retains outliers, missing samples and overlapping spans', () => {
  assert.deepEqual(distribution([null, 5, 1, 8, 3, 2]), { n: 5, p50: 3, p95: 8, p99: 8, max: 8 })
  assert.equal(distribution([]).max, null)
  assert.equal(distribution(Array.from({ length: 100 }, (_, i) => i + 1)).p95, 95)
  assert.equal(occupied([[1, 4], [2, 3], [3, 6], [9, 15]], 2, 10), 5)
})

test('join presentations by frame ID, ignore foreign processes, nested paint and frames without presentation', () => {
  const event = (ts, name, ph, id, dur) => ({ ts, pid: 1, name, ph, args: { id }, dur })
  const trace = [
    event(0, 'AnimationFrame', 'b', 'early'), event(100, 'AnimationFrame', 'e'),
    event(101, 'Paint', 'X', null, 9), event(130, 'AnimationFrame', 'b', 'lost'),
    event(170, 'AnimationFrame', 'e'), event(180, 'Paint', 'X', null, 5),
    event(190, 'AnimationFrame', 'b', 'right'), event(200, 'Layout', 'X', null, 18),
    event(210, 'AnimationFrame::Presentation', 'n', 'early'),
    event(220, 'AnimationFrame', 'e'), event(222, 'Paint', 'X', null, 20),
    event(224, 'Paint', 'X', null, 4), { ...event(225, 'Layout', 'X', null, 40), pid: 2 },
    event(260, 'AnimationFrame::Presentation', 'n', 'right'),
  ]
  const frame = frameIndex(trace, 1)
  assert.deepEqual(frame(120, 140), { frame: 'right', presentation: 260, layout: .018, style: 0, paint: .025 })
  assert.deepEqual(frame(300, 310), {})
  const run = { events: trace, processes: [
    { processes: [{ id: 2, cpuTime: 3, type: 'GPU', rssKiB: 1024 }] },
    { processes: [{ id: 2, cpuTime: 4, type: 'GPU', rssKiB: 512 }] },
  ] }
  assert.equal(resources(run).peakMiB, 1)
  assert.equal(resources(run).gpuProcessCpuSeconds, 1)
  assert.equal(resources({}).cpuSeconds, null)
})

function interaction(panel, full) {
  const marks = []
  const mark = (name, startTime) => marks.push({ name, startTime })
  let time = 10
  function pair(name, phase = name) {
    mark('receive:' + name, time)
    mark('state:' + phase, time + 1)
    mark('dom:' + phase, time + 3)
    time += 10
  }
  pair('sidebar')
  pair('forks')
  for (const [i, action] of ['first', 'other', 'cached', 'long'].entries()) {
    pair(action, 'task-t' + [1, 2, 1, 0][i])
    if (i < 3) pair('back-' + i, 'route-/tasks/ongoing')
  }
  const sent = full ? 90 : 30
  const deliveries = []
  for (let seq = 1; seq <= sent; seq++) {
    deliveries.push({ seq, sent: time - 7 })
    pair('event-' + seq)
  }
  const typed = 'x'.repeat(full ? 32 : 6)
  for (let i = 1; i <= typed.length; i++) {
    mark('key-start-' + i, time - 5)
    pair('key-' + i)
  }
  return { panel, sent, marks, deliveries, origin: 0, typed, actual: typed, resources: [], duration: full ? 60000 : 1500 }
}

test('queueing is distinct from dispatch and Vue, missing frames stay missing', () => {
  const run = interaction(false, false)
  const rows = samples(run)
  const key = rows.at(-1)
  assert.equal(key.toFrame, null)
  assert.equal(key.toDOM, 8)
  assert.equal(key.dispatch, 1)
  assert.equal(key.update, 2)
  assert.equal(rows.find(r => r.name === 'live').queue, 7)
  run.marks.pop()
  assert.throws(() => samples(run), /reversed marks/)
})

test('separate list and board startup and reject incomplete matrices or reordered SSE', () => {
  const starts = [false, true].flatMap(panel => [false, true].flatMap(board =>
    ['cold', 'warm'].map(cache => ({ panel, board, cache, resources: [], marks: [
      { name: 'state:list', startTime: 1 }, { name: 'dom:list', startTime: 2 },
      { name: 'state:board', startTime: 1 }, { name: 'dom:board', startTime: 3 },
      { name: 'state:board', startTime: 3 }, { name: 'dom:board', startTime: 4 },
    ] }))))
  assert.equal(samples(starts[0])[0].toDOM, 2)
  assert.equal(samples(starts[2])[0].toDOM, 4)
  validate(Array(20).fill(starts).flat(), 'starts')
  const smoke = [...starts, interaction(true, false), interaction(false, false)]
  validate(smoke, 'smoke')
  assert.throws(() => validate(smoke, 'passes'))
  const runs = Array.from({ length: 5 }, () => [interaction(false, true), interaction(true, true)]).flat()
  validate(runs, 'passes')
  runs[0].deliveries.reverse()
  assert.throws(() => validate(runs, 'passes'))
})

test('the page probe records browser input, storage and SSE independently', t => {
  const handlers = {}
  const values = new Map()
  const marks = []
  const site = []
  class Database {
    transaction() { return Object.assign(new EventTarget(), { mode: 'readwrite' }) }
  }
  const scope = {
    window: globalThis, top: globalThis, action: 'sidebar', phase: name => marks.push('state:' + name),
    location: { origin: 'http://loopback' },
    localStorage: { setItem: (k, v) => values.set(k, v) },
    IDBDatabase: Database, EventSource: EventTarget, sample: null, deliveries: [], storageSpans: [],
    addEventListener: (name, fn) => { handlers[name] = fn },
    document: { querySelector: () => site, createElement: () => ({}) },
    MutationObserver: class {
      constructor(fn) { this.fn = fn }
      observe() { this.fn() }
      disconnect() {}
    },
    performance: {
      now: () => 5, timeOrigin: 42, setResourceTimingBufferSize() {}, mark: name => marks.push(name),
      getEntriesByType: type => type === 'mark' ? marks.map(name => ({ name, startTime: 5 }))
        : [{ name: 'http://loopback/api', serverTiming: [{ name: 'fixture', duration: 1 }] }],
    },
  }
  site.append = item => site.push(item)
  for (const [key, value] of Object.entries(scope)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { value, configurable: true, writable: true })
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, key, previous)
      else delete globalThis[key]
    })
  }
  instrument({ board: true, panel: true })
  assert.equal(site[0].src, '/site')
  assert.equal(values.get('agentrq:tasks:view'), 'kanban')
  handlers.click()
  handlers.keydown({ timeStamp: 1 })
  handlers.input({ target: { tagName: 'TEXTAREA' } })
  new Database().transaction().dispatchEvent(new Event('complete'))
  new EventSource().dispatchEvent(new MessageEvent('message', { data: '{"payload":{"seq":1},"sent":45}' }))
  const data = snapshot()
  assert.deepEqual(data.marks.map(m => m.name), ['receive:sidebar', 'receive:key-1', 'key-start-1', 'state:key-1', 'receive:event-1'])
  assert.equal(data.resources[0].path, '/api')
  assert.equal(data.storageSpans[0].mode, 'readwrite')
  assert.equal(data.deliveries[0].sent, 45)
})

test('the trace keeps only relevant events, orders chunks and rejects overflow', async () => {
  const session = new EventEmitter()
  let dataLossOccurred = false
  session.send = async method => {
    if (method === 'Tracing.end') session.emit('Tracing.tracingComplete', { dataLossOccurred })
    if (method === 'SystemInfo.getProcessInfo') return { processInfo: [{ id: process.pid, cpuTime: 2 }] }
  }
  session.detach = async () => {}
  const browser = { newBrowserCDPSession: () => session }
  const page = { context: () => ({ newCDPSession: () => session }) }
  const stop = await trace(page)
  session.emit('Tracing.dataCollected', { value: [{ name: 'Paint', ts: 42 }, { name: 'other' }, { cat: 'blink.user_timing', ts: 1 }] })
  assert.deepEqual((await stop()).map(e => e.ts), [1, 42])
  dataLossOccurred = true
  await assert.rejects(await trace(page), /overflow/)
  const finish = await monitor(browser)
  const samples = await finish()
  assert.equal(samples.length, 2)
  assert.equal(samples[0].processes[0].cpuTime, 2)
})
