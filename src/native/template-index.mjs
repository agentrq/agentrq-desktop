// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Run from any directory after npm ci in the pinned frontend.
// Source locations use the compiler's one-based line and column numbers.
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const src = new URL('../', import.meta.url)
const require = createRequire(new URL('agentrq/frontend/package.json', src))
const { parse } = require('vue/compiler-sfc')

function* elements(node) {
  if (node.tag) yield node
  for (const child of node.children ?? []) yield* elements(child)
}

function registry(name) {
  return readFileSync(new URL(name, import.meta.url), 'utf8').trimEnd().split(/\r?\n/)
    .map(line => line.split('\t'))
}

const owners = [
  ...registry('components.tsv').map(([id, , source]) => [id, source]),
  ...registry('exclusions.tsv'),
]

for (const [owner, source] of owners) {
  if (!source.endsWith('.vue')) continue
  const filename = fileURLToPath(new URL(source, src))
  const { descriptor, errors } = parse(readFileSync(filename, 'utf8'), { filename })
  if (errors.length) throw new AggregateError(errors, source)
  for (const node of elements(descriptor.template.ast)) {
    const { line, column } = node.loc.start
    const attrs = node.props.map(p => p.loc.source)
    console.log(JSON.stringify({ owner, source, line, column, tag: node.tag, attrs }))
  }
}
