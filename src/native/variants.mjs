// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { createRequire } from 'node:module'

const require = createRequire(import.meta.dirname + '/../agentrq/frontend/package.json')
const { babelParse } = require('vue/compiler-sfc')

// Preserve non-boolean declarations for review. Never evaluate defaults
// from the pinned application while enumerating its input space.
export function propDeclarations(script) {
  const props = {}
  const ast = babelParse(script, { sourceType: 'module' })
  for (const statement of ast.program.body) {
    const expressions = statement.declarations?.map(d => d.init) ?? [statement.expression]
    for (const expr of expressions) {
      if (expr?.callee?.name !== 'defineProps') continue
      for (const { key, value } of expr.arguments[0].properties) {
        const name = key.name ?? key.value
        const type = value.properties?.find(p => p.key.name === 'type')?.value ?? value
        props[name] = { boolean: type.name === 'Boolean', declaration: script.slice(value.start, value.end) }
      }
    }
  }
  return props
}

export function* combinations(keys, index = 0, values = {}) {
  if (index === keys.length) {
    yield values
    return
  }
  for (const value of [false, true]) {
    yield* combinations(keys, index + 1, { ...values, [keys[index]]: value })
  }
}
