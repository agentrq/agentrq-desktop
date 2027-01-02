// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs'
import test from 'node:test'
import { macProcesses, socketTicks } from './scripts/smoke-processes.mjs'
import { licenses } from './scripts/licenses.mjs'
import { packagePlan, phases, previewConfig, stageBundle, windowsResource } from './package.mjs'

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')
const manifest = read('Cargo.toml')
const app = JSON.parse(read('bundle/tauri.conf.json'))

test('only native release targets, no shell resources or updater signatures', () => {
  for (const arch of ['arm64', 'x64']) {
    const linux = packagePlan('linux', arch, manifest)
    assert.equal(linux.platform, 'linux')
    assert.equal(linux.formats, 'deb,appimage')
    assert.ok(linux.bundle.linux.deb.depends.includes('xwayland'))
    assert.ok(linux.bundle.linux.deb.depends.includes('xdg-utils'))
    assert.ok(linux.bundle.linux.deb.depends.includes('cups-client'))
    assert.ok(linux.bundle.linux.deb.depends.some(need => need.includes('libasound2')))
    const mac = packagePlan('darwin', arch, manifest)
    assert.equal(mac.platform, 'macos')
    assert.equal(mac.formats, 'app,dmg')
    assert.equal(mac.bundle.macOS.signingIdentity, '-')
    for (const { bundle } of [linux, mac, packagePlan('win32', 'x64', manifest)]) {
      assert.deepEqual(bundle.resources, ['THIRD-PARTY-LICENSES.txt'])
      assert.equal(bundle.createUpdaterArtifacts, false)
    }
  }
  for (const [os, cpu] of [['win32', 'arm64'], ['linux', 'ia32'], ['freebsd', 'x64']]) {
    assert.throws(() => packagePlan(os, cpu, manifest), /Unsupported/)
  }
  assert.throws(() => packagePlan('linux', 'x64', manifest.replace(app.version, '0.0.0')), /versions differ/)
})

test('release packages register both URL schemes with a single launcher', () => {
  assert.deepEqual(app.plugins['deep-link'].desktop.schemes, ['agentrq', 'agentrq-tauri'])
  assert.match(read('bundle/Info.plist'), /<key>CFBundleURLSchemes<\/key>\s*<array>\s*<string>agentrq<\/string>\s*<string>agentrq-tauri<\/string>\s*<\/array>/)
  assert.match(read('bundle/launcher.desktop'), /^MimeType=x-scheme-handler\/agentrq;x-scheme-handler\/agentrq-tauri;$/m)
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
  // GPUI's build script links the manifest.
  assert.doesNotMatch(rc, /^1 24 /m)
})

test('a release can compile and bundle in separate steps', () => {
  assert.deepEqual(phases(['x64']), { compile: true, bundle: true })
  assert.deepEqual(phases(['x64', '--compile']), { compile: true, bundle: false })
  assert.deepEqual(phases(['x64', '--bundle']), { compile: false, bundle: true })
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

test('a staging directory under the native workspace owns its Cargo metadata', () => {
  const stage = mkdtempSync(join(import.meta.dirname, 'bundle-'))
  try {
    const cwd = stageBundle(stage, () => {}, true)
    const metadata = execFileSync('cargo', ['metadata', '--no-deps', '--format-version=1'], { cwd })
    const { workspace_root, packages } = JSON.parse(metadata)
    assert.equal(realpathSync(workspace_root), realpathSync(cwd))
    assert.equal(packages[0].targets[0].name, previewConfig().mainBinaryName)
    assert.deepEqual(JSON.parse(readFileSync(join(cwd, 'tauri.conf.json'))), previewConfig())
    assert.match(readFileSync(join(stage, 'preview.svg'), 'utf8'), /<circle.*#fbbf24/)
  } finally {
    rmSync(stage, { recursive: true })
  }
})

test('both macOS variants describe microphone use and allow audio input', () => {
  const info = read('bundle/Info.plist')
  const entitlements = read('bundle/entitlements.mac.plist')
  assert.match(info, /NSMicrophoneUsageDescription<\/key>\s*<string>[^<]*microphone/)
  assert.match(entitlements, /com.apple.security.device.audio-input<\/key>\s*<true\/>/)
  assert.equal(previewConfig().bundle.macOS.entitlements, app.bundle.macOS.entitlements)
})

test('Mac updater signing is independent of Apple signing and notarization', { skip: process.platform === 'win32' }, () => {
  const { bundle } = packagePlan('darwin', 'arm64', manifest, true, false)
  assert.equal(bundle.createUpdaterArtifacts, true)
  assert.equal(bundle.macOS.signingIdentity, '-')

  // Exercise the workflow's shell with fake credentials and no packaging tools.
  const workflow = read('../../.github/workflows/release.yml')
  const step = workflow.split('- name: Sign and bundle')[1].split('run: |')[1].split(/\n      \S/)[0]
  const run = env => spawnSync('bash', ['-ec', `
    node() { echo "bundle $TAURI_SIGNING_PRIVATE_KEY $APPLE_CERTIFICATE $APPLE_ID $APPLE_PASSWORD $APPLE_TEAM_ID"; }
    tar() { :; }
    codesign() { echo "$*"; }
    xcrun() { echo "$*"; }
    ${step}
  `], { encoding: 'utf8', env: { RUNNER_OS: 'macOS', IS_TAG: 'true', UPDATER_KEY: 'key', ...env } })
  const apple = { MAC_CERT: 'cert', NOTARY_ID: 'id', NOTARY_PASSWORD: 'pass', NOTARY_TEAM_ID: 'team' }
  for (const missing of ['MAC_CERT', 'NOTARY_ID', 'NOTARY_PASSWORD', 'NOTARY_TEAM_ID', null]) {
    const result = run(missing ? { ...apple, [missing]: '' } : apple)
    assert.equal(result.status, 0, result.stderr)
    assert.match(result.stdout, /--verify --deep --strict/)
    assert.equal(result.stdout.includes('::warning::'), Boolean(missing))
    assert.equal(result.stdout.includes('stapler validate'), !missing)
    const signing = missing === 'MAC_CERT' ? '' : missing ? 'cert' : 'cert id pass team'
    assert.equal(result.stdout.split('\n').find(line => line.startsWith('bundle')).trim(), ('bundle key ' + signing).trim())
  }
  const failed = run({ UPDATER_KEY: '' })
  assert.notEqual(failed.status, 0)
  assert.match(failed.stderr, /Missing updater signing key/)
})

test('release staging keeps the installed identity, feed and signing settings', () => {
  const stage = mkdtempSync(join(import.meta.dirname, 'bundle-'))
  try {
    const project = stageBundle(stage)
    assert.deepEqual(JSON.parse(readFileSync(join(project, 'tauri.conf.json'))), app)
    assert.equal(app.build, undefined)
    assert.match(readFileSync(join(project, app.bundle.linux.deb.desktopTemplate), "utf8"), /^Exec={{exec}} %u$/m)
    assert.ok(readFileSync(join(project, app.bundle.windows.nsis.installerHooks)).length)
    for (const os of ['darwin', 'linux', 'win32']) {
      const { bundle } = packagePlan(os, 'x64', manifest, true, true)
      assert.equal(bundle.createUpdaterArtifacts, os !== 'linux')
      assert.equal(bundle.macOS?.signingIdentity, undefined)
    }
  } finally {
    rmSync(stage, { recursive: true })
  }
})

test('third-party notices include fonts, package identifiers and distributed license text', () => {
  const pkg = { name: 'sample', version: '1.2.3', license: 'MIT', source: 'registry', manifest_path: join(import.meta.dirname, '../../Cargo.toml') }
  const text = licenses([pkg, { name: 'private' }])
  assert.match(text, /sample 1\.2\.3 — MIT/)
  assert.ok(text.includes(read('../../LICENSE').trim()))
  assert.ok(text.includes(read('crates/ui/fonts/Inter-LICENSE').trim()))
  assert.ok(text.includes(read('crates/ui/fonts/Mono-LICENSE').trim()))
  assert.ok(!text.includes('private undefined'))
})

test('Mac shutdown checks every observed PID, even if a different page opened last', () => {
  const desktop = '10 WebKit.WebContent', page = '12 WebKit.WebContent'
  const gpu = '15 WebKit.GPU', other = '18 WebKit.WebContent'
  const sample = macProcesses([desktop])
  assert.deepEqual(sample([desktop, page]), [page])
  assert.deepEqual(sample([gpu]), [gpu])
  assert.deepEqual(sample([desktop, page, gpu, other], true), [page, gpu])
  assert.deepEqual(sample([other], true), [])
})

test('socket probe counts sends, including split and coalesced frames', () => {
  const events = []
  const read = socketTicks(n => events.push(n), () => events.push('closed'))
  const frame = Buffer.from([0x81, 0x82, 1, 2, 3, 4, 49 ^ 1, 50 ^ 2])
  read(frame.subarray(0, 3))
  assert.deepEqual(events, [])
  read(Buffer.concat([frame.subarray(3), frame, Buffer.from([0x88, 0x80, 0, 0, 0, 0])]))
  assert.deepEqual(events, [12, 12, 'closed'])
  assert.throws(() => socketTicks(() => {}, () => {})(Buffer.from([0x81, 1])))
})
