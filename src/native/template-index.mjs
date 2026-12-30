// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Run from any directory after npm ci in the pinned frontend.
// Source locations use the compiler's one-based line and column numbers.
import { combinations, propDeclarations } from './variants.mjs'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const src = new URL('../', import.meta.url)
const require = createRequire(new URL('agentrq/frontend/package.json', src))
const DIRECTIVE = 7 // Vue compiler NodeTypes.DIRECTIVE
const { parse } = require('vue/compiler-sfc')

// A repeated control can sit inside several branches. Carry the parent
// conditions, including the earlier alternatives excluded by a v-else.
function* elements(parent, inherited = []) {
  let alternatives = []
  for (const node of parent.children ?? []) {
    if (!node.tag) continue
    const conditions = [...inherited]
    const branch = node.props.find(p => ['if', 'else-if', 'else'].includes(p.name) && p.type === DIRECTIVE)
    if (!branch || branch.name === 'if') alternatives = []
    for (const previous of alternatives) conditions.push('!(' + previous + ')')
    if (branch?.exp) {
      alternatives.push(branch.exp.content)
      conditions.push(branch.exp.content)
    }
    for (const prop of node.props) {
      if (prop.type === DIRECTIVE && ['for', 'show', 'slot'].includes(prop.name)) conditions.push(prop.loc.source)
    }
    yield { node, conditions }
    yield* elements(node, conditions)
  }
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
  if (process.argv.includes('--variants')) {
    if (!/^[A-Z]+[0-9]+$/.test(owner)) continue
    const props = propDeclarations(descriptor.scriptSetup?.content ?? '')
    const flags = Object.keys(props).filter(name => props[name].boolean)
    for (const inputs of combinations(flags)) {
      console.log(JSON.stringify({ owner, source, props, inputs }))
    }
    continue
  }
  for (const { node, conditions } of elements(descriptor.template.ast)) {
    const { line, column } = node.loc.start
    const attrs = node.props.map(p => p.loc.source)
    console.log(JSON.stringify({ owner, source, line, column, tag: node.tag, attrs, conditions }))
  }
}
