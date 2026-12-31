// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Use only the existing installer generator. Never run the shell's build hooks.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { collectArtifacts } from '../tauri/scripts/collect-artifacts.mjs'
import { cargoVersion } from '../tauri/scripts/check-versions.mjs'

const native = import.meta.dirname
const tauri = join(native, '../tauri')
const config = JSON.parse(readFileSync(join(tauri, 'src-tauri/tauri.conf.json'), 'utf8'))
const { version, productName, mainBinaryName } = config

export function packagePlan(os, cpu, manifest) {
  const workspace = manifest.replace('[package]', '[gallery]').replace('[workspace.package]', '[package]')
  if (cargoVersion(workspace) !== version) throw Error('Native and installer versions differ')
  const platform = { linux: 'linux', darwin: 'macos', win32: 'windows' }[os]
  if (!platform || !['arm64', 'x64'].includes(cpu) || (os === 'win32' && cpu !== 'x64')) {
    throw Error('Unsupported release target')
  }
  // null removes all shell resources from the merged configuration.
  const bundle = { resources: null, createUpdaterArtifacts: false }
  if (os === 'linux') {
    // The bundler adds GTK and WebKitGTK. GPUI also needs a Vulkan driver.
    bundle.linux = { deb: { depends: ['xwayland', 'libvulkan1', 'libxkbcommon-x11-0', 'libx11-xcb1'] } }
  } else if (os === 'darwin') {
    bundle.macOS = { signingIdentity: '-' }
  } else {
    bundle.windows = { webviewInstallMode: { type: 'downloadBootstrapper', silent: true } }
  }
  return { platform, bundle, formats: { linux: 'deb,appimage', darwin: 'app,dmg', win32: 'nsis' }[os] }
}

export function windowsResource() {
  const number = version.replaceAll('.', ',') + ',0'
  return `1 ICON "icons/icon.ico"
1 VERSIONINFO
FILEVERSION ${number}
PRODUCTVERSION ${number}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "${productName}"
      VALUE "ProductName", "${productName}"
      VALUE "FileVersion", "${version}"
      VALUE "ProductVersion", "${version}"
      VALUE "OriginalFilename", "${mainBinaryName}.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
`
}

function build() {
  const run = (command, args, options = {}) =>
    execFileSync(command, args, { cwd: native, stdio: 'inherit', ...options })
  const os = process.platform
  const arch = process.argv[2] ?? process.arch
  const { platform, bundle, formats } = packagePlan(os, arch, readFileSync(join(native, 'Cargo.toml'), 'utf8'))
  if (arch !== process.arch && os !== 'darwin') throw Error('Use a matching Linux or Windows runner')
  const target = os === 'darwin' ? (arch === 'x64' ? 'x86_64' : 'aarch64') + '-apple-darwin' : ''
  const flags = target ? ['--target', target] : []
  const root = resolve(native, process.env.CARGO_TARGET_DIR || 'target')
  const outDir = join(root, 'packages')
  const symbols = join(root, 'symbols')
  for (const dir of [outDir, symbols]) mkdirSync(dir, { recursive: true })
  const stage = mkdtempSync(join(root, 'bundle-'))
  const release = join(stage, target, 'release')
  mkdirSync(release, { recursive: true })
  const name = 'agentrq-desktop-native'
  const source = join(root, target, 'release', name)
  const dest = join(release, mainBinaryName)
  const args = ['rustc', '--locked', '--release', '-p', 'app', '--bin', name, ...flags]
  if (os === 'win32') {
    const rc = join(stage, 'app.rc')
    const res = join(stage, 'app.res')
    writeFileSync(rc, windowsResource())
    run('rc.exe', ['/fo', res, rc], { cwd: join(tauri, 'src-tauri') })
    args.push('--', '-C', 'link-arg=' + res)
  }
  run('cargo', args)
  if (os === 'linux') {
    const debug = join(symbols, mainBinaryName + '.debug')
    run('objcopy', ['--only-keep-debug', source, debug])
    run('objcopy', ['--strip-all', '--add-gnu-debuglink=' + debug, source, dest])
  } else if (os === 'darwin') {
    run('dsymutil', [source, '-o', join(symbols, mainBinaryName + '.dSYM')])
    run('strip', ['-S', '-x', '-o', dest, source])
  } else {
    copyFileSync(source + '.exe', dest + '.exe')
    const pdb = name.replaceAll('-', '_') + '.pdb'
    copyFileSync(join(root, 'release', pdb), join(symbols, pdb))
  }

  run(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'bundle', '--ci',
    '--no-binary-patching', ...flags, '--bundles', formats, '--config', JSON.stringify({ bundle })],
    { cwd: tauri, env: { ...process.env, CARGO_TARGET_DIR: stage } })
  const bundleDir = join(release, 'bundle')
  collectArtifacts({ bundleDir, outDir, platform, arch })
  if (os === 'darwin') {
    run('tar', ['-czf', join(outDir, `AgentRQ-Tauri-${version}-${arch}.app.tar.gz`),
      '-C', join(bundleDir, 'macos'), productName + '.app'])
  }
  rmSync(stage, { recursive: true })
}

if (import.meta.main) build()
