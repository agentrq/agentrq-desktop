// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'

export const notices = 'THIRD-PARTY-LICENSES.txt'

// Cargo includes build dependencies. Keep those notices too, and print a
// shared text only once, with every package that distributes it.
export function licenses(packages) {
  const index = ['AgentRQ third-party software', '']
  const texts = new Map()
  function include(name, file) {
    const text = readFileSync(file, 'utf8').trim()
    if (!text) return
    if (!texts.has(text)) texts.set(text, new Set())
    texts.get(text).add(name)
  }
  for (const font of ['Inter', 'Mono']) {
    include(font, new URL('../crates/ui/fonts/' + font + '-LICENSE', import.meta.url))
  }
  // Our copies in vendor/ have no source, and are as much other people's work.
  for (const pkg of packages.filter(p => p.source || /[\\/]vendor[\\/]/.test(p.manifest_path))) {
    const name = pkg.name + ' ' + pkg.version
    const root = dirname(pkg.manifest_path)
    index.push(name + ' — ' + (pkg.license || pkg.license_file) + ' — https://crates.io/crates/' + pkg.name + '/' + pkg.version)
    if (pkg.license_file) include(name, join(root, pkg.license_file))
    for (const entry of readdirSync(root, { withFileTypes: true })) {
      if (entry.isFile() && /^(licen[sc]e|copying|notice|copyright)([._-]|$)/i.test(entry.name)) {
        include(name, join(root, entry.name))
      }
    }
  }
  for (const [text, names] of texts) index.push('', [...names].join(', '), '', text)
  return index.join('\n') + '\n'
}

export function targetLicenses(target) {
  const cwd = new URL('../', import.meta.url)
  const platform = target || execFileSync('rustc', ['--print', 'host-tuple'], { cwd, encoding: 'utf8' }).trim()
  const metadata = execFileSync('cargo', ['metadata', '--locked', '--format-version', '1', '--filter-platform', platform],
    { cwd, maxBuffer: 64 * 1024 * 1024 })
  return licenses(JSON.parse(metadata).packages)
}
