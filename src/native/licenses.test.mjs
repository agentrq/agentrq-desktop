// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { allowedLicense, licenses, targetLicenses } from './scripts/licenses.mjs'

for (const target of [
  'aarch64-unknown-linux-gnu', 'x86_64-unknown-linux-gnu',
  'aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-pc-windows-msvc',
]) {
  test('locked licences and complete notices for ' + target, () => {
    const text = targetLicenses(target)
    assert.match(text, /agentrq\/task-title-350m-ONNX — Apache-2.0/)
    assert.match(text, /ibm-granite\/granite-4.0-350m — Apache-2.0/)
    assert.match(text, /OpenAI Whisper Base — MIT/)
    assert.match(text, /The ggml authors/)
    assert.match(text, /The Project Symphonia Developers/)
    assert.match(text, /symphonia [^ ]+ — MPL-2.0 — Source: https:\/\/crates.io\/api\/v1\/crates\/symphonia\//)
    const version = target === 'x86_64-apple-darwin' ? '1.22.0' : '1.31.0'
    const file = new URL('./licenses/onnxruntime-' + version + '.txt', import.meta.url)
    assert.ok(text.includes(readFileSync(file, 'utf8').trim()))
    if (target.endsWith('darwin')) {
      assert.match(text, /gpui_platform_apple .* — Apache-2.0/)
      assert.match(text, /Copyright \(c\) Mads Marquart/)
    }
    if (target.endsWith('msvc')) {
      assert.match(text, /Copyright \(c\) 2021 Bill Avery/)
      assert.match(text, /WebView2LoaderStatic.lib — Microsoft.Web.WebView2 1.0.3800.47/)
    }
  })
}

test('every required term must be allowed and one alternative suffices', () => {
  for (const expression of [
    'CDLA-Permissive-2.0', 'GPL-3.0-only OR MIT', 'MIT/Apache-2.0', 'MIT / Apache-2.0', 'Apache-2.0 WITH LLVM-exception',
    '(GPL-2.0-only OR ISC) AND (Zlib OR LGPL-2.1-only)', 'MIT OR BSD-3-Clause AND AGPL-3.0-only', 'MPL-2.0+',
  ]) assert.ok(allowedLicense(expression), expression)
  for (const expression of [
    null, '', 'no licence', 'LicenseRef-Unknown', 'MIT OR', 'MIT WITH Classpath-exception-2.0',
    'GPL-2.0-only', 'AGPL-3.0-or-later', 'LGPL-2.1+', 'MIT AND GPL-3.0-only',
    '(MIT OR ISC) AND (GPL-2.0-only OR LGPL-2.0-only)',
  ]) assert.equal(allowedLicense(expression), false, String(expression))
})

test('a notice alone is insufficient, and an empty, absent or unlicensed package fails', t => {
  const dir = mkdtempSync(join(tmpdir(), 'licences-'))
  t.after(() => rmSync(dir, { recursive: true }))
  const pkg = { source: 'registry', name: 'sample', version: '1.0.0', manifest_path: join(dir, 'Cargo.toml') }
  writeFileSync(join(dir, 'NOTICE'), 'keep this notice')
  assert.throws(() => licenses([pkg]), /sample 1.0.0 — no licence/)
  pkg.license = 'MIT'
  assert.throws(() => licenses([pkg]), /No licence text for sample 1.0.0/)
  pkg.authors = ['An Author <author@example.org>']
  const text = licenses([pkg])
  assert.match(text, /Copyright \(c\) An Author\n\nPermission is hereby granted/)
  assert.match(text, /keep this notice/)
  pkg.license_file = 'legal/terms'
  const file = join(dir, pkg.license_file)
  mkdirSync(dirname(file))
  writeFileSync(file, ' ')
  assert.throws(() => licenses([pkg]), /Empty licence text/)
  writeFileSync(file, 'the exact distributed terms')
  assert.match(licenses([pkg]), /the exact distributed terms/)
  pkg.license = 'GPL-2.0-only'
  assert.throws(() => licenses([pkg]), /sample 1.0.0 — GPL-2.0-only/)
})
