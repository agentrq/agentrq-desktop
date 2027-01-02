// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Replay the 1.5.0 updater on a disposable runner. Only the previous
// checkout gets a test public key and a file in place of the HTTP body.
// No release key is needed and the candidate is never built here.
import { homedir } from 'node:os'
import { profileCheck } from './upgrade-profile.mjs'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { hash } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { generateManifest } from '../src/native/scripts/collect-artifacts.mjs'

const read = file => readFileSync(file, 'utf8')
const sha = file => hash('sha256', readFileSync(file))
const old = resolve('previous/src/native')
const config = join(old, 'bundle/tauri.conf.json')
const candidate = resolve('candidate')
const version = JSON.parse(read(join(import.meta.dirname, '../src/native/package.json'))).version
const key = resolve('test.key')
const mac = process.platform === 'darwin'
const win = process.platform === 'win32'
const run = (file, args, options) => execFileSync(file, args, { stdio: 'inherit', timeout: 120000, ...options })

// Use the actual selector, streaming verifier and installation code from
// the previous tag. The test program runs inside the old bundle on macOS.
function prepare() {
  const conf = JSON.parse(read(config))
  assert.equal(conf.version, '1.5.0')
  conf.plugins.updater.pubkey = read(key + '.pub').trim()
  writeFileSync(config, JSON.stringify(conf))
  const crate = join(old, 'crates/system')
  const path = join(crate, 'src/updates.rs')
  const source = read(path)
  const begin = source.indexOf('let mut response = client()?')
  const end = source.indexOf('let mut file = tempfile::Builder', begin)
  assert(begin > 0 && end > begin && source.slice(begin, end).includes('.get(&self.url)'))
  writeFileSync(path, source.slice(0, begin) + `let mut response = std::fs::File::open(
            std::path::Path::new("candidate").join(self.url.rsplit('/').next().unwrap())
        ).map_err(err)?;
        let len = Some(response.metadata().map_err(err)?.len());
        ` + source.slice(end) + `
pub fn rehearse() -> Result<()> {
    let feed = serde_json::from_slice(&std::fs::read("feed.json").map_err(err)?).map_err(err)?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(err)?;
    let update = select(&feed, &current, std::env::consts::OS, std::env::consts::ARCH)?
        .ok_or("no update selected")?;
    println!("Selected {}", update.url);
    let target = update.version.clone();
    let verified = update.download(|_| {})?;
    println!("Verified signature and version {}", target);
    #[cfg(any(windows, target_os = "macos"))]
    {
        std::fs::create_dir_all(crate::directory().map_err(err)?).map_err(err)?;
        verified.install()?;
    }
    Ok(())
}
`)
  mkdirSync(join(crate, 'examples'), { recursive: true })
  writeFileSync(join(crate, 'examples/rehearse.rs'),
    'fn main() { system::updates::rehearse().expect("update failed"); }\n')
}

function snapshot(exe, name) {
  const output = resolve('evidence', name + '.png')
  run(exe, ['--demo', '--screenshot', '/login', output])
  assert(readFileSync(output).length > 1000)
}

function verifyVersion(exe, expected) {
  const version = mac
    ? execFileSync('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', '-o', '-', join(exe, '../../Info.plist')])
    : execFileSync('pwsh', ['-NoProfile', '-Command', '(Get-Item -LiteralPath $env:EXE).VersionInfo.ProductVersion'],
        { env: { ...process.env, EXE: exe } })
  assert.equal(version.toString().trim(), expected)
  console.log('Installed version', expected)
}

function verifyLinks(exe, bundle) {
  if (win) {
    const script = [
      "$ErrorActionPreference = 'Stop'",
      "foreach ($scheme in 'agentrq', 'agentrq-tauri') {",
      '  $entry = Get-Item "HKCU:\\Software\\Classes\\$scheme"',
      '  if ($entry.GetValueNames() -notcontains "URL Protocol") { throw $scheme }',
      '  $cmd = (Get-Item "$($entry.PSPath)\\shell\\open\\command").GetValue("")',
      '  Write-Output "$scheme -> $cmd"',
      '  if ($cmd -ne (\'"\' + $env:EXE + \'" "%1"\')) { throw $scheme }',
      '}',
    ].join('\n')
    run('pwsh', ['-NoProfile', '-Command', script], { env: { ...process.env, EXE: exe } })
  } else {
    // Ask Launch Services about the actual installed path, not just Info.plist.
    run('swift', ['-e', [
      'import AppKit',
      'let target = URL(fileURLWithPath: ProcessInfo.processInfo.environment["BUNDLE"]!).resolvingSymlinksInPath().path',
      'for scheme in ["agentrq", "agentrq-tauri"] {',
      '    let url = URL(string: scheme + "://tasks/active")!',
      '    let handlers = NSWorkspace.shared.urlsForApplications(toOpen: url).map { $0.resolvingSymlinksInPath().path }',
      '    print(scheme, handlers)',
      '    guard handlers.contains(target) else { exit(1) }',
      '}',
    ].join('\n')], { env: { ...process.env, BUNDLE: bundle } })
  }
}

async function update() {
  assert.equal(process.env.RUNNER_ENVIRONMENT, 'github-hosted')
  assert(mac || win)
  assert.equal(version, '1.6.0')
  const arch = process.arch
  const suffix = arch + (mac ? '.app.tar.gz' : '.exe')
  const original = 'AgentRQ-Tauri-1.5.0-' + suffix
  mkdirSync(candidate)
  const input = resolve('packages', 'AgentRQ-Tauri-' + version + '-' + suffix)
  if (win) assert.equal(sha(input), sha(resolve('packages', 'AgentRQ-' + version + '-' + suffix)))
  const archive = join(candidate, 'AgentRQ-Tauri-' + version + '-' + suffix)
  const digest = sha(input)
  console.log('Package from run', process.env.PACKAGE_RUN, input, 'SHA-256', digest)
  copyFileSync(input, archive)
  const cli = resolve('src/native/node_modules/@tauri-apps/cli/tauri.js')
  try {
    run(process.execPath, [cli, 'signer', 'sign', '-f', key, '-p', '', '--app-version', version, archive],
      { stdio: ['ignore', 'ignore', 'ignore'] })
  } finally {
    rmSync(key, { force: true })
  }
  const replayDigest = sha(archive)
  console.log('Update payload', archive, 'SHA-256', replayDigest)
  assert.equal(replayDigest, digest)
  writeFileSync('feed.json', JSON.stringify(generateManifest({ dir: candidate, version, tag: 'v' + version })))

  const bundle = resolve('AgentRQ.app')
  const dir = mac ? join(bundle, 'Contents/MacOS') : join(process.env.LOCALAPPDATA, 'AgentRQ')
  const exe = join(dir, mac ? 'agentrq-tauri' : 'agentrq-tauri.exe')
  const driver = join(old, 'target/debug/examples', mac ? 'rehearse' : 'rehearse.exe')
  const checker = mac ? join(dir, 'rehearse') : driver
  const extracted = resolve('expected')
  mkdirSync(extracted)
  mkdirSync('evidence')
  assert(!existsSync(exe))
  console.log('Published 1.5.0 SHA-256', process.env.PREVIOUS_SHA256)
  console.log('Starting package SHA-256', sha(original))
  assert.equal(sha(original), process.env.PREVIOUS_SHA256)
  if (mac) {
    run('tar', ['-xzf', original])
    run('tar', ['-xzf', input, '-C', extracted])
  } else {
    run(resolve(original), ['/S'])
    run('7z', ['e', input, '-o' + extracted, '-r', 'agentrq-tauri.exe', 'THIRD-PARTY-LICENSES.txt'])
  }
  const expected = mac ? join(extracted, 'AgentRQ.app/Contents/MacOS/agentrq-tauri') : join(extracted, 'agentrq-tauri.exe')
  const before = sha(exe)
  const after = sha(expected)
  assert.notEqual(before, after)
  verifyVersion(exe, '1.5.0')
  snapshot(exe, '1.5.0')
  const data = mac ? join(homedir(), 'Library/Application Support') : process.env.LOCALAPPDATA
  const verifyAutomaticRestart = await profileCheck(join(data, 'agentrq-native'), exe)
  if (mac) copyFileSync(driver, checker)
  run(checker, [])
  const notices = 'THIRD-PARTY-LICENSES.txt'
  const resource = mac ? join(bundle, 'Contents/Resources', notices) : join(dir, notices)
  const expectedText = sha(mac ? join(extracted, 'AgentRQ.app/Contents/Resources', notices) : join(extracted, notices))
  // NSIS starts asynchronously. Wait for the installed files without starting the app.
  for (let retry = 0; retry < 90; retry++) {
    try {
      if (sha(exe) === after && sha(resource) === expectedText) break
    } catch (error) {
      if (!['ENOENT', 'EBUSY', 'EACCES', 'EPERM'].includes(error.code)) throw error
    }
    await sleep(1000)
  }
  console.log('Executable from package SHA-256', after)
  console.log('Installed executable SHA-256', sha(exe))
  assert.equal(sha(exe), after)
  assert.equal(sha(resource), expectedText)
  assert(read(resource).includes('AgentRQ third-party software'))
  console.log('Installed licence file matches package', resource, expectedText)
  verifyVersion(exe, version)
  // The original process has exited. Only the updater can have started
  // the signed-in app. Check its requests before starting a screenshot.
  await verifyAutomaticRestart()
  verifyLinks(exe, bundle)
  snapshot(exe, version)
  const result = {
    commit: process.env.PACKAGE_SHA, run: process.env.PACKAGE_RUN, version, arch,
    package: basename(input), sha256: digest, replayDigest, before, after, licenceDigest: expectedText,
    checks: ['version', 'mute', 'busy queue with file, stationary and moved', 'direct fork combined drafts and no resend', 'automatic restart', 'saved sign-in', 'settings', 'draft', 'licences', 'agentrq://', 'agentrq-tauri://'],
  }
  console.log(result)
  writeFileSync('evidence/installed.json', JSON.stringify(result, null, 2))
}

if (process.argv[2] === 'prepare') prepare()
else update().then(() => process.exit(0), error => {
  console.error(error)
  process.exit(1)
})
