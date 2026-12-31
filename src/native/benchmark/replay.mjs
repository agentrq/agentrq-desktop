// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { once } from 'node:events'
import { fixture, tasks, now } from '../capture/data.mjs'

export const forks = 250
const array = (n, fn) => Array.from({ length: n }, (_, i) => fn(i))
const spaces = array(forks + 21, i => ({
  id: 'w' + i, name: i === 0 ? 'Observatory' : i <= forks ? 'Observatory-' + i : 'Survey ' + i,
  agentConnected: i !== forks + 1 && i !== 3, ...(i && i <= forks && { forkOfId: 'w0' }),
}))
// One offline parent still has a connected child.
spaces.push({ id: 'south', name: 'Survey 251-south', agentConnected: true, forkOfId: 'w251' })
const list = array(10000, i => {
  const w = spaces[i < 3 ? 0 : 1 + i % (forks - 1)]
  return { ...tasks[0], id: 't' + i, title: 'Observation number ' + i, owner: tasks[i % 2].owner,
    workspaceId: w.id, workspaceName: w.name, status: i < 3 ? 'ongoing' : ['ongoing', 'completed', 'notstarted'][i % 3] }
})
const overview = spaces.map(w => {
  const rows = list.filter(t => t.workspaceId === w.id)
  const counts = { ongoing: 0, completed: 0, notstarted: 0, queued: 0 }
  for (const t of rows) counts[t.status]++
  counts.queued = counts.notstarted
  return { workspaceId: w.id, counts, tasks: rows.slice(0, 3) }
})
const messages = array(5000, i => ({
  id: 'm' + i, sender: i % 2 ? 'agent' : 'human',
  text: 'Reading ' + i + (i % 100 === 99 ? ' ![Sky](/api/v1/workspaces/w0/tasks/t0/attachments/sky)' : '')
    + (i % 10 === 1 ? '\n\n```js\nconst exposure = 3\n```' : ' **North** and _east_'),
  createdAt: new Date(Date.parse(now) - (5000 - i) * 1000).toISOString(),
  ...(i % 100 === 99 && { attachments: [{ id: 'sky', filename: 'sky.png', mimeType: 'image/png' }] }),
}))

export function response(path, query, short = false) {
  if (path === '/workspaces') return { workspaces: spaces }
  if (path === '/tasks/overview') return { workspaces: overview }
  const ws = path.match(/^\/workspaces\/(\w+)/)?.[1]
  if (ws && path === '/workspaces/' + ws) return { workspace: spaces.find(w => w.id === ws) }
  if (path.endsWith('/tasks')) {
    const status = query.get('status')?.split(',')
    const offset = Number(query.get('offset'))
    const limit = Number(query.get('limit') || 50)
    const rows = path.startsWith('/teams/') ? fixture(path).tasks : list
    return { tasks: rows.filter(t => (!ws || t.workspaceId === ws) && (!status || status.includes(t.status)))
      .slice(offset, offset + limit) }
  }
  const id = path.match(/\/tasks\/t(\d+)$/)?.[1]
  if (id) return { task: { ...list[id], messages: id === '0' && !short ? messages : messages.slice(0, 2) } }
  return fixture(path)
}

const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=', 'base64')
export async function serve(root, short = false) {
  const streams = new Set()
  const requests = []
  const server = createServer(async (req, res) => {
    const start = performance.now()
    const { pathname, searchParams } = new URL(req.url, 'http://localhost')
    const path = pathname.replace(/^\/api(\/v1)?/, '')
    const asset = pathname === '/' || /^\/assets\/[\w.-]+$/.test(pathname)
    if (path.endsWith('/events') || path === '/events/stream') {
      res.writeHead(200, { 'Content-Type': 'text/event-stream' })
      res.write(': ready\n\n')
      if (path === '/workspaces/w0/events') streams.add(res)
      res.on('close', () => streams.delete(res))
      return
    }
    let type = 'application/json'
    let body
    if (asset) {
      type = pathname === '/' ? 'text/html' : pathname.endsWith('.css') ? 'text/css' : 'text/javascript'
      body = await readFile(join(root, pathname === '/' ? 'index.html' : pathname))
    } else if (path === '/site') {
      type = 'text/html'
      body = '<title>Fixed observing site</title><h1>Observation station</h1>'
    } else if (path.endsWith('/attachments/sky')) {
      type = 'image/png'
      body = png
    } else {
      body = JSON.stringify(response(path, searchParams, short))
    }
    const ms = performance.now() - start
    const kind = asset ? 'file' : 'fixture'
    requests.push({ path: req.url, kind, ms, at: performance.timeOrigin + start })
    res.writeHead(200, { 'Content-Type': type, 'Server-Timing': kind + ';dur=' + ms,
      'Cache-Control': asset && pathname !== '/' ? 'max-age=3600' : 'no-store' })
    res.end(body)
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  return {
    url: 'http://127.0.0.1:' + server.address().port, requests, streams,
    send(seq) {
      const payload = { taskId: 't0', full: true, turn: Date.parse(now) + 1000, seq, text: 'Live update ' + seq }
      const event = { type: 'agent.draft', payload, sent: performance.timeOrigin + performance.now() }
      for (const res of streams) res.write('data: ' + JSON.stringify(event) + '\n\n')
    },
    close() { server.close(); server.closeAllConnections() },
  }
}
