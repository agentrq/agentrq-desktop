// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { copyFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { archive, desktop, git } from '../capture/archive.mjs'

const base = resolve(process.argv[2])
const repositories = resolve(process.argv[3])
const tracks = {}
for (const [track, rev] of [['pins', 'HEAD'], ['desktop', 'a9cd5688bdf1417600572783b4b5ea4cd7574b63'], ['preview', null]]) {
  const source = { desktop: rev && git(desktop, 'rev-parse', rev) }
  for (const [key, name, main] of [
    ['core', 'agentrq', 'a446749148c876e944890a691a139e90c0a40ea5'],
    ['pro', 'agentrq-pro', '7ffbad781aa2c32ecd0717cae6082266cab7f5fa'],
  ]) source[key] = rev ? git(desktop, 'rev-parse', rev + ':src/' + name) : main
  const root = archive(base, track, source, repositories)
  copyFileSync(new URL('../capture/vite.capture.mjs', import.meta.url), join(root, 'vite.capture.mjs'))
  copyFileSync(new URL('theme-entry.mjs', import.meta.url), join(root, 'entry.mjs'))
  tracks[track] = source
}
writeFileSync(join(base, 'tracks.json'), JSON.stringify(tracks, null, 2))
