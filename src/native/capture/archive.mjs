// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { link } from '../../tauri/scripts/link-addons.mjs'

export const desktop = fileURLToPath(new URL('../../../', import.meta.url))
export const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8' }).trim()

export function archive(base, track, source, repositories = join(desktop, 'src')) {
  const src = join(base, track, 'src')
  mkdirSync(join(base, track))
  for (const [key, name] of [['core', 'agentrq'], ['pro', 'agentrq-pro']]) {
    const folder = join(src, name)
    mkdirSync(folder, { recursive: true })
    const tar = join(base, track, name + '.tar')
    git(join(repositories, name), 'archive', '--output=' + tar, source[key])
    // Git Bash tar treats a drive letter followed by a colon as a remote host.
    execFileSync('tar', ['-xf', '../../' + name + '.tar'], { cwd: folder })
  }
  const root = join(src, 'agentrq/frontend')
  copyFileSync(new URL('../../tauri/scripts/link-addons.mjs', import.meta.url), join(root, 'link-addons.mjs'))
  link(src, { exclude: () => join(src, 'exclude') })
  const html = readFileSync(join(src, 'agentrq/desktop/src/renderer/index.html'), 'utf8')
  writeFileSync(join(root, 'index.html'), html.replace('/main.js', '/entry.mjs'))
  return root
}
