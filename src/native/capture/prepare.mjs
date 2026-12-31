// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { copyFileSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { archive, desktop, git } from './archive.mjs'

const base = resolve(process.argv[2])
const sources = new URL('sources.json', import.meta.url)
const versions = JSON.parse(readFileSync(sources))
for (const [track, source] of Object.entries(versions)) {
  for (const [key, name] of [['core', 'agentrq'], ['pro', 'agentrq-pro']]) {
    assert.equal(versions.pins[key], git(desktop, 'rev-parse', source.desktop + ':src/' + name))
  }
  const root = archive(base, track, source)
  for (const name of ['entry.mjs', 'data.mjs', 'vite.capture.mjs']) {
    copyFileSync(new URL(name, import.meta.url), join(root, name))
  }
}
copyFileSync(sources, join(base, 'sources.json'))
