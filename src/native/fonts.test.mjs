// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'

test('native text uses registered faces or named system monospace fonts', () => {
  const allowed = new Set(['AgentRQ Inter', 'AgentRQ Mono', 'SF Mono', '.AppleSystemUIFontMonospaced', 'Menlo',
    'Consolas', 'Courier New', 'Liberation Mono', 'DejaVu Sans Mono'])
  for (const dir of ['crates', 'gallery/src', 'src']) {
    const root = join(import.meta.dirname, dir)
    for (const path of readdirSync(root, { recursive: true }).filter(p => p.endsWith('.rs'))) {
      const code = readFileSync(join(root, path), 'utf8')
      // Require shared selectors, including assignments made outside a text run.
      const literal = /(?:\bfont(?:_family)?\s*\(|\.family\s*=|code_face\s*=\s*Some\(|\bconst \w*(?:FACE|FONT)\w*:\s*&str\s*=)\s*(?:format!\()?\s*"([^"]+)"/g
      for (const [, name] of code.matchAll(literal)) assert.ok(allowed.has(name), path + ': ' + name)
      if (path.endsWith('fonts.rs')) {
        const declarations = code.split('\n').filter(line => /const .*: &str =|^\s*\["/.test(line)).join('\n')
        for (const [, name] of declarations.matchAll(/"([^"]+)"/g)) {
          assert.ok(allowed.has(name), name)
        }
      }
    }
  }
})
