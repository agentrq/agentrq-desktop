// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

export const notices = 'THIRD-PARTY-LICENSES.txt'

// Compare the final payload with the generator's output. Linux adds the
// AppImage inventory after Tauri has copied the target's common text.
export function checkPackages({ platform, product, packages, stage, expected, appDir }, run = execFileSync) {
  const dir = join(stage, 'verify')
  mkdirSync(dir)
  const artifact = ext => packages.find(file => file.endsWith('.' + ext))
  function check(path) {
    if (!expected.trim() || readFileSync(path, 'utf8') !== expected) {
      throw Error('Missing or changed notices in ' + path)
    }
  }

  if (platform === 'windows') {
    run('7z', ['x', artifact('exe'), '-o' + dir, notices])
    check(join(dir, notices))
  } else if (platform === 'macos') {
    const resource = join(product + '.app', 'Contents/Resources', notices)
    run('tar', ['-xzf', artifact('app.tar.gz'), '-C', dir])
    check(join(dir, resource))
    const mount = join(stage, 'mounted')
    run('hdiutil', ['attach', '-readonly', '-nobrowse', '-mountpoint', mount, artifact('dmg')])
    try {
      check(join(mount, resource))
    } finally {
      run('hdiutil', ['detach', mount])
    }
  } else {
    const resource = join('usr/lib', product, notices)
    run('dpkg-deb', ['-x', artifact('deb'), dir])
    check(join(dir, resource))
    const image = artifact('AppImage')
    const offset = run(image, ['--appimage-offset']).toString().trim()
    const text = run('unsquashfs', ['-cat', '-offset', offset, image, resource], { maxBuffer: 64 * 1024 * 1024 }).toString()
    if (text !== readFileSync(join(appDir, resource), 'utf8') ||
        !text.startsWith(expected + '\nAppImage shared libraries and WebKit helpers')) {
      throw Error('Missing or changed notices in ' + image)
    }
    return text
  }
  return expected
}

const targets = ['linux-arm64', 'linux-x64', 'macos-arm64', 'macos-x64', 'windows-x64']

// Each build uploads a uniquely named copy. Combine only after all five
// legs succeed so parallel downloads cannot overwrite one another.
export function releaseNotices(dir) {
  const files = targets.map(target => join(dir, target + '-' + notices))
  const sections = files.map((file, i) => {
    const text = readFileSync(file, 'utf8')
    if (!text.trim()) throw Error('Empty ' + file)
    const label = targets[i] + (targets[i].startsWith('linux') ? ' (.deb and AppImage, system library list for AppImage only)' : '')
    return '=== ' + label + ' ===\n\n' + text
  })
  writeFileSync(join(dir, notices), sections.join('\n'))
  for (const file of files) rmSync(file)
}

if (import.meta.main) releaseNotices(process.argv[2])
