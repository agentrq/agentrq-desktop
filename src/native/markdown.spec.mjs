// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// Keep the pinned renderer and the Rust reader on the same block and span fixtures.
import { expect, test } from 'vitest'
import { BUILT_IN_DRAWERS, builtInBlock } from '../agentrq/frontend/src/drawers/builtIn.js'
import { splitFences } from '../agentrq/frontend/src/utils/markdownBlocks.js'
import { renderMarkdown } from '../agentrq/frontend/src/utils/markdown.js'
import { readFileSync } from 'node:fs'

const fixtures = readFileSync(import.meta.dirname + '/crates/content/tests/markdown.json', 'utf8')
const cases = JSON.parse(fixtures.replaceAll('{long}', 'word '.repeat(4096)))

function spans(node, prefix = '') {
  const runs = []
  function add(mark, value) {
    if (!value) return
    if (runs.at(-1)?.[0] === mark) runs.at(-1)[1] += value
    else runs.push([mark, value])
  }
  add('', prefix)
  function visit(n) {
    if (n.nodeType === 3) {
      const p = n.parentElement
      const link = p.closest('a')
      const style = ['strong', 'em', 'del', 'code'].filter(tag => p.closest(tag))
      if (link) style.push(link.getAttribute('href') || link.getAttribute('data-file-url'))
      add(style.join(' '), n.textContent.replace(/\n$/, ''))
    } else if (n.matches('br')) add('', '\n')
    else if (n.matches('input')) add('', n.checked ? '☑' : '☐')
    else if (!n.matches('ul,ol,button')) n.childNodes.forEach(visit)
  }
  node.childNodes.forEach(visit)
  return runs
}

function structure(source) {
  const root = document.createElement('div')
  root.innerHTML = renderMarkdown(source)
  const result = []
  function blocks(parent, quote = 0, depth = 0) {
    for (const n of parent.childNodes) {
      if (n.nodeType === 3) {
        // Escaped HTML blocks sit directly in the fragment.
        const literal = n.textContent.trim()
        if (literal && parent.localName !== 'li') result.push(['p', [['', literal]]])
        continue
      }
      const tag = n.localName
      if (n.matches('.rich-head,button')) continue
      const block = (kind, value) => result.push(['>'.repeat(quote) + ' '.repeat(depth) + kind, value])
      if (tag === 'blockquote') blocks(n, quote + 1, depth)
      else if (tag === 'ul' || tag === 'ol') {
        let index = n.start || 1
        for (const item of n.children) {
          // Use Pano's checkbox-only marker for native unordered tasks.
          const task = item.matches(':has(> input[type="checkbox"], > p:first-child > input[type="checkbox"])')
          const prefix = tag === 'ol' ? (index++) + '. ' : task ? '' : '- '
          const paragraphs = item.querySelectorAll(':scope > p')
          if (!paragraphs.length) block(' p', spans(item, prefix))
          for (const [i, p] of paragraphs.entries()) block(' p', spans(p, i ? '' : prefix))
          blocks(item, quote, depth + 1)
        }
      } else if (parent.localName === 'li') continue
      else if (n.matches('p,h1,h2,h3,h4,h5,h6')) block(tag, spans(n))
      else if (tag === 'table') block(tag, [...n.rows].map(row => [...row.cells].map(cell => spans(cell))))
      else if (tag === 'pre') {
        const code = n.querySelector('code')
        block('code ' + code.className.replace(/^language-/, ''), code.textContent.replace(/\n$/, ''))
      } else if (tag === 'div') blocks(n, quote, depth)
      else throw Error('Unhandled block ' + tag)
    }
  }
  blocks(root)
  return result
}

test('pinned message Markdown matches the native reader fixtures', () => {
  for (const [input, expected] of cases) {
    expect(structure(input), input).toEqual(expected)
  }
})

test('pinned message diagrams match the native reader fixtures', () => {
  const fixtures = readFileSync(import.meta.dirname + '/crates/content/tests/diagrams.json', 'utf8')
  for (const [input, expected] of JSON.parse(fixtures)) {
    const diagrams = splitFences(input, BUILT_IN_DRAWERS)
      .filter(s => s.type === 'block' && builtInBlock(s.language, s.source))
      .map(s => [s.language, s.source])
    expect(diagrams, input).toEqual(expected)
  }
})
