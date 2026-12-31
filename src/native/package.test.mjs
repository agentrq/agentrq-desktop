// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { packagePlan, previewConfig, windowsResource } from './package.mjs'

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')
const manifest = read('Cargo.toml')
const app = JSON.parse(read('../tauri/src-tauri/tauri.conf.json'))

test('only native release targets, no shell resources or updater signatures', () => {
  for (const arch of ['arm64', 'x64']) {
    const linux = packagePlan('linux', arch, manifest)
    assert.equal(linux.platform, 'linux')
    assert.equal(linux.formats, 'deb,appimage')
    assert.ok(linux.bundle.linux.deb.depends.includes('xwayland'))
    const mac = packagePlan('darwin', arch, manifest)
    assert.equal(mac.platform, 'macos')
    assert.equal(mac.formats, 'app,dmg')
    assert.equal(mac.bundle.macOS.signingIdentity, '-')
    for (const { bundle } of [linux, mac, packagePlan('win32', 'x64', manifest)]) {
      assert.equal(bundle.resources, null)
      assert.equal(bundle.createUpdaterArtifacts, false)
    }
  }
  for (const [os, cpu] of [['win32', 'arm64'], ['linux', 'ia32'], ['freebsd', 'x64']]) {
    assert.throws(() => packagePlan(os, cpu, manifest), /Unsupported/)
  }
  assert.throws(() => packagePlan('linux', 'x64', manifest.replace(app.version, '0.0.0')), /versions differ/)
})

test('Windows installs WebView2 and carries the installed icon and version', () => {
  const { platform, formats, bundle } = packagePlan('win32', 'x64', manifest)
  assert.equal(platform, 'windows')
  assert.equal(formats, 'nsis')
  assert.equal(bundle.windows.webviewInstallMode.type, 'downloadBootstrapper')
  const rc = windowsResource()
  assert.ok(rc.includes('ICON "icons/icon.ico"'))
  assert.ok(rc.includes('FILEVERSION ' + app.version.replaceAll('.', ',') + ',0'))
  assert.ok(rc.includes('"' + app.mainBinaryName + '.exe"'))
  assert.ok(rc.includes('"ProductName", "' + app.productName + '"'))
})

test('Preview has no shell associations, migration hooks or updater', () => {
  const preview = previewConfig()
  assert.equal(preview.productName, 'AgentRQ Preview')
  assert.equal(preview.mainBinaryName, 'agentrq-preview')
  assert.equal(preview.identifier, 'com.agentrq.desktop.preview')
  assert.equal(preview.version, app.version)
  assert.equal(preview.plugins, undefined)
  assert.equal(preview.bundle.createUpdaterArtifacts, false)
  assert.equal(preview.bundle.fileAssociations, undefined)
  assert.equal(preview.bundle.linux, undefined)
  assert.equal(preview.bundle.windows.nsis.installerHooks, undefined)
  assert.equal(preview.bundle.macOS.infoPlist, undefined)
  const rc = windowsResource(preview)
  assert.ok(rc.includes('"ProductName", "AgentRQ Preview"'))
  assert.ok(rc.includes('"agentrq-preview.exe"'))
})
