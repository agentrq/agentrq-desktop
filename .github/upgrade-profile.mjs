// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { hash, randomUUID } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'

const json = file => JSON.parse(readFileSync(file, 'utf8'))
const save = (file, data) => writeFileSync(file, JSON.stringify(data))
const digest = data => hash('sha256', data)

async function waitFor(test, step) {
  for (let i = 0; i < 150; i++) {
    if (test()) return
    await sleep(400)
  }
  throw Error('Timed out waiting for ' + step)
}

// Only the published 1.5.0 process can receive a new session. The updated
// app has to recover it from its own cookie store on the runner.
export async function profileCheck(root, exe) {
  assert(!existsSync(root), 'Expected a fresh profile directory')
  const cookie = 'at=' + randomUUID()
  const user = { id: 'reader', name: 'Reader', email: 'reader@example.invalid', picture: '' }
  let previous = true
  let restored = false
  let connected = false
  // Reproduce 1.5.0 Saved::value and the workspace:task keys on disk.
  const ids = ['stay', 'move']
  const queued = id => ({
    key: 'client-' + id, text: 'Waiting ' + id, held: false, refused: false,
    atts: [{ filename: id + '.txt', mimeType: 'text/plain', data: Buffer.from('File ' + id).toString('base64') }],
  })
  const oldDraft = 'Follow-up from home'
  const forkDraft = 'Already in fork'
  const pending = { ...queued('accepted'), atts: [] }
  let accepted
  let created = false
  let missing = false
  let posts = 0
  const emit = (type, payload) => {
    assert(streams.size > 0)
    for (const stream of streams) stream.write('data: ' + JSON.stringify({ type, payload }) + '\n\n')
  }
  const sent = []
  const reads = new Set()
  const streams = new Set()
  let free = false
  const space = id => {
    if (id === 'accepted') return accepted ? 'fork' : 'home'
    return previous || id === 'stay' ? 'home' : 'fork'
  }
  const record = id => ({
    id, workspaceId: space(id), status: 'ongoing', title: 'Test ' + id, body: 'Busy agent',
    messages: id === 'accepted' && accepted
      ? [{ id: 'single', sender: 'human', text: accepted.text, clientKey: accepted.clientKey, createdAt: '2027-01-01T01:00:00Z' }]
      : [{ id: 'usage', sender: 'agent', createdAt: '2027-01-01T00:00:00Z',
      metadata: { type: 'agent_usage', ...(free || id === 'accepted' ? { reportedAt: '2027-01-01T00:01:00Z' } : { turnStartedAt: '2027-01-01T00:00:00Z' }) } }],
  })
  const server = createServer(async (request, response) => {
    const { pathname } = new URL(request.url, 'http://127.0.0.1')
    const signedIn = request.headers.cookie?.split('; ').includes(cookie)
    let data = {}
    if (pathname === '/api/v1/auth/user') {
      if (previous) response.setHeader('Set-Cookie', cookie + '; HttpOnly; Path=/; Max-Age=3600')
      else if (signedIn) restored = true
      else response.statusCode = 401
      data = user
    } else if (pathname === '/api/v1/auth/config') {
      data = { passwordEnabled: true }
    } else if (pathname === '/api/v1/workspaces') {
      if (signedIn) connected = true
      data = { workspaces: ['home', 'fork'].map(id => ({
        id, name: id, agentConnected: true, agentSupportsStop: true, agentEndsTurns: true,
        ...(id === 'fork' && { forkOfId: 'home' }),
      })) }
    } else if (pathname === '/api/v1/tasks') {
      data = { tasks: [...ids, 'accepted'].map(record) }
    } else if (pathname.startsWith('/api/v1/workspaces/') && pathname.includes('/tasks/')) {
      const [, , , , workspace, , id, action] = pathname.split('/')
      if (!action && request.method === 'GET') {
        console.log(previous ? '1.5.0' : '1.6.0', 'history', workspace, id, space(id) === workspace ? 200 : 404)
        if (space(id) !== workspace) {
          if (id === 'accepted') {
            assert(previous, 'Expected direct fork access after restart')
            missing = true
          }
          response.statusCode = 404
        } else {
          reads.add(id)
          data = { task: record(id) }
        }
      } else if (action === 'respond') {
        assert(signedIn)
        if (id === 'accepted') {
          assert.equal(++posts, 1, 'Accepted reply resent')
          assert(previous && workspace === 'home')
          let body = ''
          for await (const chunk of request) body += chunk
          accepted = JSON.parse(body).response
          assert.equal(accepted.clientKey, pending.key)
          assert.equal(accepted.text, pending.text)
          emit('task.deleted', { id, workspaceId: workspace })
          await sleep(250)
          response.writeHead(200, { 'Content-Type': 'application/json' })
          response.end(JSON.stringify({ task: record(id) }))
          await sleep(250)
          emit('task.created', record(id))
          created = true
          return
        }
        assert(!previous && free, 'Reply sent before the turn ended')
        assert.equal(workspace, space(id))
        assert(!sent.includes(id), 'Duplicate delivery')
        sent.push(id)
        let body = ''
        for await (const chunk of request) body += chunk
        const reply = JSON.parse(body).response
        assert.equal(reply.clientKey, queued(id).key)
        assert.equal(reply.text, queued(id).text)
        assert.deepEqual(reply.attachments.map(({ filename, mimeType, data }) => ({ filename, mimeType, data })), queued(id).atts)
        console.log('Verified one POST with original key, text and file', workspace, id)
        data = { task: record(id) }
      }
    } else if (request.headers.accept?.includes('text/event-stream')) {
      response.writeHead(200, { 'Content-Type': 'text/event-stream' })
      streams.add(response)
      response.on('close', () => streams.delete(response))
      response.write(': connected\n\n')
      return
    }
    response.setHeader('Content-Type', 'application/json')
    response.end(JSON.stringify(data))
  })
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
  const serverUrl = 'http://127.0.0.1:' + server.address().port
  const id = 'desktop'
  const config = join(root, 'agentrq-desktop.json')
  const profile = { id, label: 'Reading', partition: 'persist:profile-desktop', serverUrl, mutedWorkspaces: ['quiet'] }
  const folder = join(root, 'local', id, digest(JSON.stringify([id, serverUrl, user.id, ''])))
  const state = join(folder, 'state.json')
  const jar = join(root, 'sessions', id, digest(serverUrl), 'cookies')
  mkdirSync(folder, { recursive: true })
  save(config, { version: 3, activeProfileId: id, profiles: [profile] })
  const draft = 'Unsent draft — ' + randomUUID() + '\nSecond line'
  save(state, { version: 1, zoom: 120, view: 'Board', folded: [],
    queues: { ...Object.fromEntries(ids.map(id => ['home:' + id, [queued(id)]])), 'home:accepted': [pending] },
    drafts: { 'sample:task': draft, 'home:accepted': oldDraft, 'fork:accepted': forkDraft }, preferences: { toolsShown: 'off' } })
  function checkSaved() {
    const { activeProfileId, profiles } = json(config)
    assert.equal(activeProfileId, id)
    const saved = profiles.find(p => p.id === id)
    assert.equal(saved.serverUrl, serverUrl)
    assert.equal(saved.label, profile.label)
    assert.deepEqual(saved.mutedWorkspaces, ['quiet'])
    assert.equal(saved.account.email, user.email)
    assert(existsSync(join(folder, 'scope.json')))
    const settings = json(state)
    assert.equal(settings.drafts['sample:task'], draft)
    assert.equal(settings.zoom, 120)
    assert.equal(settings.view, 'Board')
    assert.equal(settings.preferences.toolsShown, 'off')
    console.log('Verified account, server, muted workspace, zoom, board view, tool visibility and unsent draft')
  }
  function checkWaiting() {
    const { queues } = json(state)
    for (const id of ids) assert.deepEqual(queues[space(id) + ':' + id], [queued(id)])
    assert.equal(sent.length, 0)
  }
  const link = id => 'agentrq://tasks/active/home/' + id
  const app = spawn(exe, [link('stay')], { stdio: 'ignore' })
  try {
    await waitFor(() => {
      assert.equal(app.exitCode, null, 'The starting version exited before signing in')
      return connected && existsSync(jar)
    }, '1.5.0 signed-in workspace request')
    await waitFor(() => reads.has('stay'), 'first busy task in 1.5.0')
    await sleep(1000)
    spawn(exe, [link('move')], { stdio: 'ignore' })
    await waitFor(() => reads.has('move'), 'second busy task in 1.5.0')
    await waitFor(() => streams.size, 'event stream')
    await sleep(1000)
    spawn(exe, [link('accepted')], { stdio: 'ignore' })
    await waitFor(() => created && missing && !json(state).queues['home:accepted'], 'accepted reply, move and 404')
    await sleep(1500)
    assert.equal(json(state).drafts['home:accepted'], oldDraft)
    assert.equal(json(state).drafts['fork:accepted'], forkDraft)
    console.log('1.5.0 POST accepted once, deleted / answer / created, 404, both drafts present')
    checkWaiting()
    checkSaved()
  } finally {
    if (app.exitCode === null) app.kill()
    await waitFor(() => app.exitCode !== null || app.signalCode !== null, 'the 1.5.0 process to exit')
  }
  server.closeAllConnections()
  connected = false
  reads.clear()
  previous = false
  console.log('1.5.0 saved the session. The server will no longer issue cookies.')
  return async () => {
    await waitFor(() => restored && connected, 'automatic restart with the saved session')
    checkSaved()
    console.log('Automatic restart verified before any manual launch. The updated app authenticated and requested workspaces with the saved 1.5.0 session')
    await waitFor(() => ids.every(id => reads.has(id)) && streams.size && json(state).queues['fork:move'], 'busy tasks and fork queue after restart')
    await sleep(1500)
    checkWaiting()
    console.log('Both unheld queues intact while busy, one now in fork')
    free = true
    const announce = () => {
      for (const stream of streams) for (const id of ids) {
        stream.write('data: ' + JSON.stringify({ type: 'reply.received', payload: record(id) }) + '\n\n')
      }
    }
    announce()
    await waitFor(() => sent.length === 2 && !Object.keys(json(state).queues).length, 'exactly two deliveries and cleared queues')
    announce()
    await sleep(2500)
    assert(!reads.has('accepted'))
    spawn(exe, ['agentrq-tauri://tasks/active/fork/accepted'], { stdio: 'ignore' })
    await waitFor(() => reads.has('accepted') && !json(state).drafts['home:accepted'], 'direct fork draft recovery')
    await sleep(2000)
    assert.equal(json(state).drafts['fork:accepted'], forkDraft + '\n\n' + oldDraft)
    assert.equal(posts, 1)
    console.log('Direct fork verified via legacy link, both drafts combined, no repeat POST')
    assert.deepEqual(sent.sort(), [...ids].sort())
    checkSaved()
    server.closeAllConnections()
    server.close()
  }
}
