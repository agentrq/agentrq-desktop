// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import parse from 'spdx-expression-parse'

export const notices = 'THIRD-PARTY-LICENSES.txt'

const allowed = new Set([
  'MIT', 'MIT-0', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-2-Clause',
  'BSD-3-Clause', 'ISC', 'Zlib', '0BSD', 'Unlicense', 'CC0-1.0', 'BSL-1.0',
  'Unicode-3.0', 'MPL-2.0', 'MPL-2.0+', 'CDLA-Permissive-2.0',
])

function accepts(node) {
  if (node.conjunction === 'or') return accepts(node.left) || accepts(node.right)
  if (node.conjunction === 'and') return accepts(node.left) && accepts(node.right)
  return allowed.has(node.license + (node.plus ? '+' : '') + (node.exception ? ' WITH ' + node.exception : ''))
}

export function allowedLicense(expression) {
  if (!expression) return false
  try {
    // Cargo used a slash for a choice before adopting SPDX expressions.
    return accepts(parse(expression.replaceAll('/', ' OR ')))
  } catch {
    return false
  }
}

function read(file) {
  const text = readFileSync(file, 'utf8').trim()
  if (!text) throw Error('Empty licence text in ' + file)
  return text
}

const saved = file => read(new URL('../licenses/' + file, import.meta.url))

// See licenses/README.md for the repository revisions and standard texts.
function fallback(pkg) {
  const name = pkg.name + ' ' + pkg.version
  switch (name) {
    case 'harfrust 0.5.2': return saved('harfrust')
    case 'alloc-stdlib 0.3.0': return saved('alloc-stdlib')
    case 'taffy 0.16.1': return saved('taffy')
    case 'webview2-com 0.39.1':
    case 'webview2-com-macros 0.8.1':
    case 'webview2-com-sys 0.39.1': return saved('webview2-com')
    case 'whisper-rs-sys 0.15.0': return saved('Unlicense')
  }

  let authors = pkg.authors?.map(a => a.replace(/\s*<[^>]+>$/, '')).filter(Boolean).join(', ')
  if (/^objc2-\S+ 0\.2\.2$/.test(name)) authors = 'Steven Sheldon'
  if (/^objc2-\S+ 0\.3\.2$/.test(name)) authors = 'Mads Marquart'
  if (authors) {
    if (pkg.license.split(/\s+OR\s+|\s*\/\s*/).includes('MIT')) {
      return saved('MIT').replace('<authors>', () => authors)
    }
    if (pkg.license === 'Apache-2.0' || pkg.license === 'MPL-2.0') {
      const credit = pkg.name.startsWith('symphonia') ? '2019-2022 The Project Symphonia Developers' : authors
      return 'Copyright (c) ' + credit + '\n\n' + saved(pkg.license)
    }
  }
  throw Error('No licence text for ' + name)
}

function packageTexts(pkg) {
  const root = dirname(pkg.manifest_path)
  const files = new Set()
  const extra = []
  if (pkg.license_file) files.add(join(root, pkg.license_file))
  for (const entry of readdirSync(root, { withFileTypes: true })) {
    if (!entry.isFile()) continue
    const file = join(root, entry.name)
    if (/^(licen[sc]e|copying|unlicense)([._-]|$)/i.test(entry.name)) files.add(file)
    if (/^(notice|copyright)([._-]|$)/i.test(entry.name)) extra.push(read(file))
  }
  if (pkg.name === 'whisper-rs-sys') extra.push(read(join(root, 'whisper.cpp/LICENSE')))
  return [...(files.size ? [...files].map(read) : [fallback(pkg)]), ...extra]
}

// Keep build dependencies and vendored crates. Print a shared text once.
export function licenses(packages, target, members = []) {
  const index = ['AgentRQ third-party software', '']
  const texts = new Map()
  function include(name, text) {
    if (!texts.has(text)) texts.set(text, new Set())
    texts.get(text).add(name)
  }
  for (const font of ['Inter', 'Mono']) {
    include(font, read(new URL('../crates/ui/fonts/' + font + '-LICENSE', import.meta.url)))
  }
  include('Feather — https://github.com/feathericons/feather', saved('feather'))
  include('Heroicons — https://github.com/tailwindlabs/heroicons', saved('heroicons'))
  index.push('Models downloaded on first use (weights are not bundled)',
    'agentrq/task-title-350m-ONNX — Apache-2.0 — https://huggingface.co/agentrq/task-title-350m-ONNX',
    'Based on ibm-granite/granite-4.0-350m — Apache-2.0 — https://huggingface.co/ibm-granite/granite-4.0-350m',
    'OpenAI Whisper Base — MIT — https://github.com/openai/whisper — https://huggingface.co/ggerganov/whisper.cpp', '')
  include('Title model and Granite', saved('Apache-2.0'))
  include('OpenAI Whisper', saved('whisper'))

  // The Intel Mac build links the last static archive for that target.
  const runtime = target === 'x86_64-apple-darwin' ? '1.22.0' : '1.31.0'
  const onnx = 'ONNX Runtime ' + runtime
  index.push(onnx + ' — MIT — https://github.com/microsoft/onnxruntime/tree/v' + runtime, '')
  include(onnx, saved('onnxruntime'))
  include(onnx + ' third-party notices', saved('onnxruntime-' + runtime + '.txt'))

  for (const pkg of packages) {
    if (members.includes(pkg.id) || !pkg.manifest_path) continue
    const name = pkg.name + ' ' + pkg.version
    if (!allowedLicense(pkg.license)) throw Error(name + ' — ' + (pkg.license || 'no licence') + ' is not allowed')
    const source = 'https://crates.io/api/v1/crates/' + pkg.name + '/' + pkg.version + '/download'
    index.push(name + ' — ' + pkg.license + ' — Source: ' + source)
    for (const text of packageTexts(pkg)) include(name, text)
    if (name === 'webview2-com-sys 0.39.1') {
      include('Microsoft WebView2LoaderStatic.lib — Microsoft.Web.WebView2 1.0.3800.47', saved('webview2-loader'))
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
  const { packages, workspace_members } = JSON.parse(metadata)
  return licenses(packages, platform, workspace_members)
}
