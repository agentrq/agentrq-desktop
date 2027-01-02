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

// Only the published 1.3.0 process can receive a new session. The updated
// app has to recover it from its own cookie store on the runner.
export async function profileCheck(root, exe) {
  assert(!existsSync(root), 'Expected a fresh profile directory')
  const cookie = 'at=' + randomUUID()
  const user = { id: 'reader', name: 'Reader', email: 'reader@example.invalid', picture: '' }
  let previous = true
  let restored = false
  let connected = false
  const server = createServer((request, response) => {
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
      data = { workspaces: [] }
    } else if (request.headers.accept?.includes('text/event-stream')) {
      response.writeHead(200, { 'Content-Type': 'text/event-stream' })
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
  save(state, { version: 1, zoom: 120, view: 'Board', folded: [], queues: {}, drafts: { 'sample:task': draft }, preferences: { toolsShown: 'off' } })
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
  const app = spawn(exe, [], { stdio: 'inherit' })
  try {
    await waitFor(() => {
      assert.equal(app.exitCode, null, 'The starting version exited before signing in')
      return connected && existsSync(jar)
    }, '1.3.0 signed-in workspace request')
    await sleep(1200)
    checkSaved()
  } finally {
    if (app.exitCode === null) app.kill()
    await waitFor(() => app.exitCode !== null || app.signalCode !== null, 'the 1.3.0 process to exit')
  }
  server.closeAllConnections()
  connected = false
  previous = false
  console.log('1.3.0 saved the session. The server will no longer issue cookies.')
  return async () => {
    await waitFor(() => restored && connected, 'automatic restart with the saved session')
    checkSaved()
    console.log('Automatic restart verified before any manual launch. The updated app authenticated and requested workspaces with the saved 1.3.0 session')
    server.closeAllConnections()
    server.close()
  }
}
