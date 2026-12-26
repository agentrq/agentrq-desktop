// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { spawn } from 'node:child_process'
import { EventEmitter } from 'node:events'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { startBackend } from '../scripts/lib/backend.mjs'

vi.mock('node:child_process', () => ({ spawn: vi.fn() }))

afterEach(() => vi.unstubAllGlobals())

/** What the scratch server is started with, when the shell has `env`. */
async function serverEnv(env) {
  spawn.mockReturnValue(Object.assign(new EventEmitter(), { kill: () => {} }))
  vi.stubGlobal('fetch', async () => ({ status: 401 }))
  const backend = await startBackend({ env: { ...env, VERIFY_SERVER_BIN: 'server' } })
  await backend.stop()
  return spawn.mock.lastCall[2].env
}

describe("the verify scripts' backend", () => {
  it('has an encryption key of its own for each run, whatever the shell has', async () => {
    const shell = {
      AGENTRQ_SECRETS_ENCRYPTION_KEY: 'x'.repeat(32),
      AGENTRQ_AUTH_WORKSPACE_TOKEN_KEY: 'y'.repeat(32),
    }
    const first = await serverEnv(shell)
    const second = await serverEnv(shell)
    expect(first.AGENTRQ_SECRETS_ENCRYPTION_KEY).toMatch(/^[0-9a-f]{32}$/)
    expect(second.AGENTRQ_SECRETS_ENCRYPTION_KEY).not.toBe(first.AGENTRQ_SECRETS_ENCRYPTION_KEY)
    expect(first.AGENTRQ_AUTH_WORKSPACE_TOKEN_KEY).toBe('')
  })

  it("never uses the shell's database", async () => {
    const env = await serverEnv({
      AGENTRQ_POSTGRES_ENABLED: 'true',
      AGENTRQ_SQLITE_ENABLED: 'false',
      AGENTRQ_CLUSTER_ENABLED: 'true',
    })
    expect(env.AGENTRQ_POSTGRES_ENABLED).toBe('false')
    expect(env.AGENTRQ_SQLITE_ENABLED).toBe('true')
    expect(env.AGENTRQ_CLUSTER_ENABLED).toBe('false')
  })
})
