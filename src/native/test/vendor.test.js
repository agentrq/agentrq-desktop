// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, it } from 'vitest'
import { cargoVersion } from '../scripts/check-versions.mjs'
import { licenses } from '../scripts/licenses.mjs'

const read = (file) => readFileSync(new URL('../' + file, import.meta.url), 'utf8')
const name = 'gpui_platform_apple'

// Cargo only warns when a patch no longer fits the version that is asked for,
// and then builds the published package without our change.
it('builds our copy of the renderer, in the version it was made from', () => {
  const locked = read('Cargo.lock').split('[[package]]').filter((entry) => entry.includes(`\nname = "${name}"\n`))
  expect(locked).toHaveLength(1)
  expect(locked[0]).toContain(`\nversion = "${cargoVersion(read(`vendor/${name}/Cargo.toml`))}"\n`)
  expect(locked[0]).not.toContain('\nsource = ')
  expect(read('Cargo.lock')).not.toContain('[[patch.unused]]')
})

it('keeps the licence of our copy in the list of the package', () => {
  const manifest = new URL(`../vendor/${name}/Cargo.toml`, import.meta.url)
  const list = licenses([{ name, version: '0.3.0', license: 'Apache-2.0', source: null, manifest_path: fileURLToPath(manifest) }])
  expect(list).toContain(`${name} 0.3.0 — Apache-2.0`)
  expect(list).toContain(read(`vendor/${name}/LICENSE-APACHE`).trim())
})
