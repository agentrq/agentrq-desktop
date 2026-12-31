// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { link } from '../../tauri/scripts/link-addons.mjs'

const base = resolve(process.argv[2])
const desktop = fileURLToPath(new URL('../../../', import.meta.url))
const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8' }).trim()
const sources = new URL('sources.json', import.meta.url)
const versions = JSON.parse(readFileSync(sources))
for (const [track, source] of Object.entries(versions)) {
  const src = join(base, track, 'src')
  mkdirSync(join(base, track))
  for (const [key, name] of [['core', 'agentrq'], ['pro', 'agentrq-pro']]) {
    const path = 'src/' + name
    const pinned = git(desktop, 'rev-parse', source.desktop + ':' + path)
    assert.equal(versions.pins[key], pinned)
    const folder = join(src, name)
    mkdirSync(folder, { recursive: true })
    const tar = join(base, track, name + '.tar')
    git(join(desktop, path), 'archive', '--output=' + tar, source[key])
    // Git Bash tar treats a drive letter followed by a colon as a remote host.
    execFileSync('tar', ['-xf', '../../' + name + '.tar'], { cwd: folder })
  }
  const root = join(src, 'agentrq/frontend')
  copyFileSync(new URL('../../tauri/scripts/link-addons.mjs', import.meta.url), join(root, 'link-addons.mjs'))
  link(src, { exclude: () => join(src, 'exclude') })
  for (const name of ['entry.mjs', 'data.mjs', 'vite.capture.mjs']) {
    copyFileSync(new URL(name, import.meta.url), join(root, name))
  }
  const html = readFileSync(join(src, 'agentrq/desktop/src/renderer/index.html'), 'utf8')
  writeFileSync(join(root, 'index.html'), html.replace('/main.js', '/entry.mjs'))
}
copyFileSync(sources, join(base, 'sources.json'))
