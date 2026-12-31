// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { readFile } from 'node:fs/promises'
import { once } from 'node:events'

// Keep the original events used for attribution. Avoid retaining hundreds of
// thousands of unrelated style, image and JS records for the 5k-message run.
const names = new Set(['AnimationFrame', 'AnimationFrame::Presentation', 'FramePresented',
  'EventLatency', 'Layout', 'Paint', 'UpdateLayoutTree', 'DroppedFrame', 'EventDispatch'])
export async function trace(page) {
  const client = await page.context().newCDPSession(page)
  const events = []
  client.on('Tracing.dataCollected', ({ value }) => {
    for (const e of value) if (names.has(e.name) || e.cat === 'blink.user_timing') events.push(e)
  })
  await client.send('Tracing.start', {
    categories: '-*,devtools.timeline,blink.user_timing,benchmark,disabled-by-default-devtools.timeline.frame',
  })
  return async () => {
    const done = once(client, 'Tracing.tracingComplete')
    await client.send('Tracing.end')
    const [result] = await done
    if (result.dataLossOccurred) throw Error('Trace buffer overflow')
    return events.sort((a, b) => a.ts - b.ts)
  }
}

export async function monitor(browser) {
  const session = await browser.newBrowserCDPSession()
  const samples = []
  async function sample() {
    const { processInfo } = await session.send('SystemInfo.getProcessInfo')
    const processes = await Promise.all(processInfo.map(async p => {
      const status = await readFile('/proc/' + p.id + '/status', 'utf8').catch(() => '')
      return { ...p, rssKiB: Number(status.match(/VmRSS:\s+(\d+)/)?.[1]) || null }
    }))
    samples.push({ at: Date.now(), processes })
  }
  await sample()
  const timer = setInterval(sample, 1000)
  return async () => {
    clearInterval(timer)
    await sample()
    await session.detach()
    return samples
  }
}

export function instrument(sample) {
  if (window !== top) return
  window.sample = sample
  localStorage.setItem('theme', 'light')
  localStorage.setItem('agentrq:sidebarCollapsedForks', '["w0","w251"]')
  if (sample.board) localStorage.setItem('agentrq:tasks:view', 'kanban')
  if (sample.panel) {
    localStorage.setItem('agentrq:side-panel', JSON.stringify({ open: true, width: 350 }))
    const observer = new MutationObserver(() => {
      const empty = document.querySelector('[data-side-panel-empty]')
      if (!empty) return
      observer.disconnect()
      const frame = document.createElement('iframe')
      frame.style = 'position:absolute;inset:0;width:100%;height:100%;background:white'
      frame.src = '/site'
      empty.append(frame)
    })
    observer.observe(document, { childList: true, subtree: true })
  }
  performance.setResourceTimingBufferSize(2000)
  window.deliveries = []
  window.storageSpans = []
  window.EventSource = class extends EventSource {
    constructor(...args) {
      super(...args)
      this.addEventListener('message', e => {
        const at = performance.now()
        const { payload, sent } = JSON.parse(e.data)
        performance.mark('receive:event-' + payload.seq, { startTime: at })
        deliveries.push({ seq: payload.seq, sent, at, created: e.timeStamp })
      })
    }
  }
  // IDB transaction wall time includes queuing and callback dispatch.
  const transaction = IDBDatabase.prototype.transaction
  IDBDatabase.prototype.transaction = function (...args) {
    const start = performance.now()
    const tx = transaction.apply(this, args)
    tx.addEventListener('complete', () => storageSpans.push({ start, end: performance.now(), mode: tx.mode }))
    return tx
  }
  let key = 0
  addEventListener('keydown', e => {
    performance.mark('receive:key-' + ++key)
    performance.mark('key-start-' + key, { startTime: e.timeStamp })
  }, true)
  addEventListener('input', e => {
    if (e.target.tagName === 'TEXTAREA') window.phase('key-' + key)
  })
  addEventListener('click', () => {
    if (window.action) performance.mark('receive:' + window.action)
  }, true)
}

export function snapshot() {
  return {
    origin: performance.timeOrigin, deliveries, storageSpans,
    marks: performance.getEntriesByType('mark').map(({ name, startTime }) => ({ name, startTime })),
    resources: performance.getEntriesByType('resource').map(r => ({
      path: r.name.slice(location.origin.length), start: r.startTime, end: r.responseEnd,
      request: r.requestStart, firstByte: r.responseStart, bytes: r.transferSize,
      timings: r.serverTiming.map(t => [t.name, t.duration]),
    })),
  }
}
