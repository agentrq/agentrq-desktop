// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { checkPackages, notices, releaseNotices } from './scripts/package-notices.mjs'

function scratch(t) {
  const stage = mkdtempSync(join(tmpdir(), 'notice check '))
  t.after(() => rmSync(stage, { recursive: true }))
  return stage
}

const expected = 'Package 1.0\nCopyright\nLicence text\n'
const image = expected + '\nAppImage shared libraries and WebKit helpers (paths under usr/lib)\nPackage information'

for (const [platform, extensions] of [['macos', ['app.tar.gz', 'dmg']], ['windows', ['exe']], ['linux', ['deb', 'AppImage']]]) {
  test(platform + ' checks the installed path and full text in every package', t => {
    const product = 'AgentRQ Preview'
    const packages = extensions.map(ext => 'installer.' + ext)
    for (const broken of [null, ...packages]) {
      const stage = scratch(t)
      const appDir = join(stage, 'AppDir')
      const installed = join('usr/lib', product, notices)
      const resource = join(product + '.app', 'Contents/Resources', notices)
      const seen = []
      let mounted = false
      function put(file, text) {
        mkdirSync(dirname(file), { recursive: true })
        writeFileSync(file, text)
      }
      function extract(tool, args) {
        if (tool === 'installer.AppImage') return '123\n'
        if (args[0] === 'detach') {
          mounted = false
          return
        }
        const file = packages.find(name => args.includes(name))
        seen.push(file)
        const text = file === broken ? 'Package 1.0\n' : expected
        switch (tool) {
          case '7z': return put(join(args[2].slice(2), args[3]), text)
          case 'tar': return put(join(args.at(-1), resource), text)
          case 'hdiutil':
            mounted = true
            return put(join(args.at(-2), resource), text)
          case 'dpkg-deb': return put(join(args.at(-1), installed), text)
          case 'unsquashfs':
            assert.deepEqual(args, ['-cat', '-offset', '123', 'installer.AppImage', installed])
            put(join(appDir, installed), image)
            return file === broken ? image.slice(0, -3) : image
          default: assert.fail(tool)
        }
      }
      const check = () => checkPackages({ platform, product, packages, stage, expected, appDir }, extract)
      if (broken) assert.throws(check, /Missing or changed notices/)
      else {
        assert.equal(check(), platform === 'linux' ? image : expected)
        assert.deepEqual(seen, packages)
      }
      assert.equal(mounted, false)
    }
  })
}

test('release publishes a single file containing every verified target, or fails before upload', t => {
  const dir = scratch(t)
  const targets = ['macos-arm64', 'macos-x64', 'linux-arm64', 'linux-x64', 'windows-x64']
  for (const target of targets) {
    const file = join(dir, target + '-' + notices)
    assert.throws(() => releaseNotices(dir))
    writeFileSync(file, target + ' text\n')
  }
  const last = join(dir, 'windows-x64-' + notices)
  writeFileSync(last, '')
  assert.throws(() => releaseNotices(dir), /Empty/)
  writeFileSync(last, 'windows-x64 text\n')
  releaseNotices(dir)
  assert.deepEqual(readdirSync(dir), [notices])
  const text = readFileSync(join(dir, notices), 'utf8')
  for (const target of targets) assert.ok(text.includes(target + ' text\n'))
})
