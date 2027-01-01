// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { copyFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { archive, desktop, git } from '../capture/archive.mjs'

const base = resolve(process.argv[2])
const source = { desktop: git(desktop, 'rev-parse', 'HEAD') }
for (const [key, name] of [['core', 'agentrq'], ['pro', 'agentrq-pro']]) {
  source[key] = git(desktop, 'rev-parse', source.desktop + ':src/' + name)
}
const root = archive(base, 'pins', source)
copyFileSync(new URL('../capture/vite.capture.mjs', import.meta.url), join(root, 'vite.capture.mjs'))
copyFileSync(new URL('entry.mjs', import.meta.url), join(root, 'entry.mjs'))
writeFileSync(join(base, 'pins.json'), JSON.stringify(source))
copyFileSync(new URL('providers.mjs', import.meta.url), join(root, 'providers.mjs'))
