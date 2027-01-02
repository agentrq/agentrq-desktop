// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Use only the existing installer generator. Never run the shell's build hooks.
import { execFileSync } from 'node:child_process'
import { hash } from 'node:crypto'
import { cpSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { finishAppImage } from './scripts/appimage.mjs'
import { collectArtifacts } from './scripts/collect-artifacts.mjs'
import { cargoVersion } from './scripts/check-versions.mjs'
import { targetLicenses } from './scripts/licenses.mjs'
import { checkPackages, notices } from './scripts/package-notices.mjs'

const native = import.meta.dirname
const resources = join(native, 'bundle')
const config = JSON.parse(readFileSync(join(resources, 'tauri.conf.json'), 'utf8'))
const { version } = config
const cli = join(native, 'node_modules/@tauri-apps/cli/tauri.js')

// Use an isolated bundler project. The shell auto-discovers Info.plist and
// has an NSIS migration hook that uninstalls a previous product.
export function previewConfig() {
  const { icon, category, copyright, shortDescription, longDescription } = config.bundle
  return {
    productName: 'AgentRQ Preview',
    mainBinaryName: 'agentrq-preview',
    identifier: 'com.agentrq.desktop.preview',
    version,
    bundle: {
      icon, category, copyright, shortDescription, longDescription,
      createUpdaterArtifacts: false,
      macOS: { entitlements: 'entitlements.mac.plist' },
      windows: { nsis: { installMode: 'currentUser' } },
    },
  }
}

export function stageBundle(stage, run, preview = false) {
  const app = preview ? previewConfig() : config
  const project = join(stage, 'src-tauri')
  if (preview) mkdirSync(project)
  else cpSync(resources, project, { recursive: true })
  writeFileSync(join(project, 'tauri.conf.json'), JSON.stringify(app))
  // Cargo metadata is only used to locate the already built executable.
  writeFileSync(join(project, 'Cargo.toml'), `[workspace]

[package]
name = "${app.mainBinaryName}"
version = "${version}"
edition = "2024"
description = "${app.bundle.shortDescription}"
[[bin]]
name = "${app.mainBinaryName}"
path = "main.rs"
`)
  if (!preview) return project
  if (process.platform === 'darwin') {
    const plist = join(project, 'Info.plist')
    for (const file of ['Info.plist', 'entitlements.mac.plist']) {
      copyFileSync(join(resources, file), join(project, file))
    }
    run('plutil', ['-remove', 'CFBundleURLTypes', plist])
  }
  const svg = readFileSync(join(native, '../agentrq/frontend/public/favicon.svg'), 'utf8')
  const mark = join(stage, 'preview.svg')
  writeFileSync(mark, svg.replace('</svg>', '<circle cx="26" cy="6" r="5" fill="#fbbf24" stroke="#18181b"/></svg>'))
  run(process.execPath, [cli, 'icon', mark, '-o', join(project, 'icons')])
  return project
}

export function packagePlan(os, cpu, manifest, signed = false, certificate = false) {
  if (cargoVersion(manifest, "[workspace.package]") !== version) throw Error('Native and installer versions differ')
  const platform = { linux: 'linux', darwin: 'macos', win32: 'windows' }[os]
  if (!platform || !['arm64', 'x64'].includes(cpu) || (os === 'win32' && cpu !== 'x64')) {
    throw Error('Unsupported release target')
  }
  // Both Preview and release ship the same notice file.
  const bundle = { resources: [notices], createUpdaterArtifacts: signed }
  if (os === 'linux') {
    // Sign only the final filesystem, after adding the shared library inventory.
    bundle.createUpdaterArtifacts = false
    // The bundler adds GTK and WebKitGTK. GPUI also needs a Vulkan driver.
    bundle.linux = { deb: { depends: ['xwayland', 'xdg-utils', 'libvulkan1', 'libxkbcommon-x11-0', 'libx11-xcb1', 'cups-client', 'libasound2t64 | libasound2'] } }
  } else if (os === 'darwin') {
    if (!certificate) bundle.macOS = { signingIdentity: '-' }
  } else {
    bundle.windows = { webviewInstallMode: { type: 'downloadBootstrapper', silent: true } }
  }
  return { platform, bundle, formats: { linux: 'deb,appimage', darwin: 'app,dmg', win32: 'nsis' }[os] }
}

/** A release compiles without its secrets and bundles with them: every
 * dependency's build script can read what the compiler's step can. */
export function phases(args) {
  return { compile: !args.includes('--bundle'), bundle: !args.includes('--compile') }
}

export function windowsResource({ productName, mainBinaryName } = config) {
  const number = version.replaceAll('.', ',') + ',0'
  // No manifest here: GPUI links its own as resource 1, and a second one
  // fails the link.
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
  const flag = name => process.argv.includes(name)
  const preview = flag('--preview')
  const signed = !preview && Boolean(process.env.TAURI_SIGNING_PRIVATE_KEY)
  const app = preview ? previewConfig() : config
  const { productName, mainBinaryName } = app
  const arch = process.argv.slice(2).find(arg => !arg.startsWith('--')) ?? process.arch
  const { compile, bundle: makeBundle } = phases(process.argv)
  const { platform, bundle, formats } = packagePlan(os, arch, readFileSync(join(native, 'Cargo.toml'), 'utf8'), signed, !preview && Boolean(process.env.APPLE_CERTIFICATE))
  if (arch !== process.arch && os !== 'darwin') throw Error('Use a matching Linux or Windows runner')
  const target = os === 'darwin' ? (arch === 'x64' ? 'x86_64' : 'aarch64') + '-apple-darwin' : ''
  const flags = target ? ['--target', target] : []
  const root = resolve(native, process.env.CARGO_TARGET_DIR || 'target')
  const outDir = join(root, 'packages')
  const symbols = join(root, 'symbols')
  for (const dir of [outDir, symbols]) mkdirSync(dir, { recursive: true })
  const stage = mkdtempSync(join(root, 'bundle-'))
  const project = stageBundle(stage, run, preview)
  const release = join(stage, target, 'release')
  mkdirSync(release, { recursive: true })
  const name = 'agentrq-desktop-native'
  const source = join(root, target, 'release', name)
  const dest = join(release, mainBinaryName)
  const args = ['rustc', '--locked', '--release', '-p', 'app', '--bin', name, ...flags]
  if (process.env.AGENTRQ_VOICE === '0') args.push('--no-default-features')
  args.push('--features', preview ? 'preview' : 'distribution')
  if (os === 'win32') {
    const rc = join(stage, 'app.rc')
    const res = join(stage, 'app.res')
    writeFileSync(rc, windowsResource(app))
    run('rc.exe', ['/fo', res, rc], { cwd: project })
    args.push('--', '-C', 'link-arg=' + res)
  }
  const licenseFile = join(root, target, 'release', notices)
  if (compile) {
    run('cargo', args)
    const text = targetLicenses(target)
    writeFileSync(licenseFile, text)
    writeFileSync(licenseFile + '.sha256', hash('sha256', text))
  }
  if (!makeBundle) {
    rmSync(stage, { recursive: true })
    return
  }
  // Keep cargo metadata in the unprivileged compile step.
  const expected = readFileSync(licenseFile, 'utf8')
  if (hash('sha256', expected) !== readFileSync(licenseFile + '.sha256', 'utf8')) {
    throw Error('Notices changed since compilation')
  }
  copyFileSync(licenseFile, join(project, notices))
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

  run(process.execPath, [cli, 'bundle', '--ci',
    '--no-binary-patching', ...flags, '--bundles', formats, '--config', JSON.stringify({ bundle })],
    { cwd: stage, env: { ...process.env, CARGO_TARGET_DIR: stage } })
  const bundleDir = join(release, 'bundle')
  if (os === 'linux') {
    const image = finishAppImage(join(bundleDir, 'appimage'), productName)
    if (signed) run(process.execPath, [cli, 'signer', 'sign', '--app-version', version, image])
  }
  const files = collectArtifacts({ bundleDir, outDir: preview ? stage : outDir, platform, arch, signed })
  const packages = files.map(file => {
    const path = join(outDir, preview ? file.replace('AgentRQ-Tauri-', 'AgentRQ-Preview-') : file)
    if (preview) renameSync(join(stage, file), path)
    return path
  })
  // Repacking a signed archive invalidates the updater signature.
  if (os === 'darwin' && !signed) {
    const archive = join(outDir, `AgentRQ-${preview ? 'Preview' : 'Tauri'}-${version}-${arch}.app.tar.gz`)
    run('tar', ['-czf', archive, '-C', join(bundleDir, 'macos'), productName + '.app'])
    packages.push(archive)
  }
  const appDir = join(bundleDir, 'appimage', productName + '.AppDir')
  const text = checkPackages({ platform, product: productName, packages, stage, expected, appDir })
  if (!preview) writeFileSync(join(outDir, platform + '-' + arch + '-' + notices), text)
  rmSync(stage, { recursive: true })
}

if (import.meta.main) build()
