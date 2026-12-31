// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { join } from 'node:path'
import { fixture, files, now } from './data.mjs'

export async function open(page, root, sample) {
  const log = { responses: [], errors: [], keys: [] }
  page.setDefaultTimeout(12000)
  page.on('pageerror', e => log.errors.push(e.message))
  await page.clock.setFixedTime(new Date(now))
  await page.addInitScript(sample => {
    window.sample = sample
    localStorage.setItem('theme', sample.theme)
    if (sample.board) localStorage.setItem('agentrq:tasks:view', 'kanban')
    if (sample.panel) localStorage.setItem('agentrq:side-panel', JSON.stringify({ open: true, width: 400 }))
  }, { ...sample, os: process.platform })
  let failed = false
  await page.route('**/*', async route => {
    const url = new URL(route.request().url())
    if (url.origin !== 'https://reference.invalid') return route.abort()
    if (url.pathname === '/' || /^\/assets\/[\w.-]+$/.test(url.pathname)) {
      return route.fulfill({ path: join(root, url.pathname === '/' ? 'index.html' : url.pathname) })
    }
    const path = url.pathname.replace(/^\/api(\/v1)?/, '')
    const item = { path: path + url.search, method: route.request().method(), status: 200 }
    log.responses.push(item)
    if (path === '/events/stream' || path.endsWith('/events')) { item.status = "pending"; return }
    if (sample.failure === path && (!failed || path === '/billing/founded')) {
      failed = true
      item.status = 400
      return route.fulfill({ status: 400, json: { error: { message: 'The lookup failed.' } } })
    }
    if (path === sample.pending) {
      item.status = 'pending'
      return
    }
    const kind = path.split('/').pop()
    if (sample.state === 'semicolon' && kind === 'csv') return route.fulfill({ body: 'Place;Note;Date\nNorth;"two ""stars""";Monday\n\nEast;clear;Tuesday\nWest;fog', contentType: 'text/plain' })
    if (Object.hasOwn(files, kind)) return route.fulfill({ body: files[kind], contentType: 'text/plain' })
    const body = fixture(path, sample.state)
    if (path === '/auth/user' && sample.specimen === 'providers') body.addons = sample.addons
    if (path === '/workspaces' && !url.search) body.workspaces = body.workspaces.filter(w => !w.archivedAt)
    if (path.endsWith('/tasks') && url.searchParams.has('status')) {
      body.tasks = body.tasks.filter(t => url.searchParams.get('status').split(',').includes(t.status))
    }
    return route.fulfill({ json: body })
  })
  await page.goto('https://reference.invalid')
  await page.waitForFunction(() => window.ready)
  return log
}
